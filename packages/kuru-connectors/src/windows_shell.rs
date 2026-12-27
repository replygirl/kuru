//! Built-in Windows shell work retains its native owner beyond caller drop.

use anyhow::{Context, Result, ensure};
use kuru_platform::{fs::Directory, windows::process::NativeChild};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};
use tokio::sync::{Notify, oneshot};

use crate::{
    InvocationHold,
    command_time::{CommandTime, Limit},
    native_cleanup::{self, CLEANUP_IDLE, POLL},
    shell_diagnostic::{ShellCapture, ShellFailureCategory, failure_with_cleanup},
    tools::profiles::{Launch, SetupRefused},
};

pub(crate) struct Request {
    pub(crate) path: PathBuf,
    pub(crate) source: String,
    pub(crate) launch: Launch,
}

impl Request {
    fn release(&mut self) -> Result<()> {
        if let Launch::Restricted(boundary) = &mut self.launch {
            boundary.release()?;
        }
        Ok(())
    }
}

pub(crate) struct ShellRegistry {
    inner: Arc<Inner>,
}
struct Inner {
    state: Mutex<State>,
    next: AtomicU64,
    changed: Notify,
}
#[derive(Default)]
struct State {
    closing: bool,
    storage_failed: bool,
    owners: BTreeMap<u64, Arc<Control>>,
}
pub(crate) struct Control {
    pub(crate) clock: CommandTime,
    cancelled: AtomicBool,
    changed: Notify,
}
impl Control {
    pub(crate) fn interruption(&self) -> Option<ShellFailureCategory> {
        if self.cancelled.load(Ordering::Acquire) {
            Some(ShellFailureCategory::Cancelled)
        } else if self.clock.expired() {
            Some(ShellFailureCategory::TimedOut)
        } else {
            None
        }
    }

    pub(crate) fn check_launch(&self) -> Result<()> {
        let Some(category) = self.interruption() else {
            return Ok(());
        };
        Err(crate::shell_diagnostic::failure(
            category,
            &ShellCapture::new(),
        ))
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.changed.notify_waiters();
    }
    pub(crate) async fn cancelled(&self) {
        loop {
            let notified = self.changed.notified();
            if self.cancelled.load(Ordering::Acquire) {
                return;
            }
            notified.await;
        }
    }
}
impl Drop for Inner {
    fn drop(&mut self) {
        for owner in self
            .state
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .owners
            .values()
        {
            owner.cancel();
        }
    }
}
struct Caller(Arc<Control>);
impl Drop for Caller {
    fn drop(&mut self) {
        self.0.cancel();
    }
}
struct Worker {
    registry: Weak<Inner>,
    id: u64,
}
impl Worker {
    // Storage errors can arrive after a cancelled caller has gone away.
    // Keep the outcome visible to job stop and host shutdown independently
    // of whether any native process owner is still registered.
    fn release(&self, request: &mut Request) -> Result<()> {
        if request.release().is_ok() {
            return Ok(());
        }
        if let Some(registry) = self.registry.upgrade() {
            registry
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .storage_failed = true;
        }
        Err(crate::shell_diagnostic::failure(
            ShellFailureCategory::CleanupUnconfirmed,
            &ShellCapture::new(),
        ))
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(registry) = self.registry.upgrade() {
            registry
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .owners
                .remove(&self.id);
            registry.changed.notify_waiters();
        }
    }
}

impl ShellRegistry {
    pub(crate) fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                state: Mutex::new(State::default()),
                next: AtomicU64::new(1),
                changed: Notify::new(),
            }),
        }
    }

    pub(crate) async fn execute(
        &self,
        root: Arc<Directory>,
        mut request: Request,
        limit: Limit,
        progress: Option<crate::ShellProgress>,
        hold: Option<InvocationHold>,
    ) -> Result<String> {
        ensure!(!request.source.trim().is_empty(), "shell command is empty");
        let control = Arc::new(Control {
            clock: limit.start(None),
            cancelled: AtomicBool::new(false),
            changed: Notify::new(),
        });
        let id = self.inner.next.fetch_add(1, Ordering::Relaxed);
        {
            let mut state = self
                .inner
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            ensure!(!state.closing, "shell host is shutting down");
            state.owners.insert(id, control.clone());
        }
        let caller = Caller(control.clone());
        let worker = Worker {
            registry: Arc::downgrade(&self.inner),
            id,
        };
        let (reply, result) = oneshot::channel();
        std::thread::Builder::new()
            .name("kuru-windows-shell".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(_) => {
                        drop(hold);
                        drop(worker);
                        let _ =
                            reply.send(Err(anyhow::anyhow!("Windows shell worker runtime failed")));
                        return;
                    }
                };
                let mut owner: Option<NativeChild> = None;
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    runtime.block_on(crate::tools::windows_shell_owned(
                        &root,
                        &mut request,
                        progress.as_ref(),
                        &control,
                        &mut owner,
                    ))
                }));
                let result = result.unwrap_or_else(|_| {
                    Err(failure_with_cleanup(
                        ShellFailureCategory::OperationFailed,
                        owner.is_some(),
                        &ShellCapture::new(),
                    ))
                });
                let result = match result {
                    Err(error)
                        if error
                            .downcast_ref::<crate::shell_diagnostic::ProjectedShellDiagnostic>()
                            .is_some()
                            || error.is::<SetupRefused>() =>
                    {
                        Err(error)
                    }
                    Err(_) => {
                        let unconfirmed = owner
                            .as_mut()
                            .is_some_and(|owner| !matches!(owner.try_wait(), Ok(Some(_))));
                        Err(if unconfirmed {
                            failure_with_cleanup(
                                ShellFailureCategory::OperationFailed,
                                true,
                                &ShellCapture::new(),
                            )
                        } else {
                            crate::shell_diagnostic::failure(
                                ShellFailureCategory::OperationFailed,
                                &ShellCapture::new(),
                            )
                        })
                    }
                    Ok(result) => Ok(result),
                };
                let retaining = owner
                    .as_mut()
                    .is_some_and(|owner| !matches!(owner.try_wait(), Ok(Some(_))));
                if !retaining {
                    drop(owner);
                    let result = worker.release(&mut request).and(result);
                    drop(request);
                    drop(runtime);
                    drop(hold);
                    drop(worker);
                    let _ = reply.send(result);
                    return;
                }
                // Do not offer an unrestricted retry while native cleanup
                // is pending, even if startup had refused before user code.
                let result = match result {
                    Err(error) if error.is::<SetupRefused>() => Err(failure_with_cleanup(
                        ShellFailureCategory::CleanupUnconfirmed,
                        true,
                        &ShellCapture::new(),
                    )),
                    result => result,
                };
                let _ = reply.send(result);
                if let Some(mut owner) = owner {
                    runtime.block_on(async {
                        while !matches!(owner.try_wait(), Ok(Some(_))) {
                            if native_cleanup::terminate(&mut owner).await.is_ok() {
                                break;
                            }
                            // Reuse the native wait's poll interval solely for
                            // retrying retained cleanup; it grants no admission.
                            tokio::time::sleep(POLL).await;
                        }
                    });
                }
                // The live roots and private temporary directory remain held
                // until the last process has left the Job.
                let _ = worker.release(&mut request);
                drop(request);
                drop(hold);
                drop(worker);
            })
            .context("cannot start retained Windows shell owner")?;
        let result = tokio::select! {
            biased;
            result = result => result.context("Windows shell owner ended without a result")?,
            true = caller.0.clock.handoff_stalled(CLEANUP_IDLE) => Err(failure_with_cleanup(
                ShellFailureCategory::CleanupUnconfirmed,
                true,
                &ShellCapture::new(),
            )),
        };
        drop(caller);
        result
    }

    pub(crate) async fn shutdown(&self) -> Result<()> {
        self.close();
        self.wait_for_cleanup().await
    }

    pub(crate) fn close(&self) {
        let mut state = self
            .inner
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.closing = true;
        for owner in state.owners.values() {
            owner.cancel();
        }
    }

    pub(crate) fn has_owners(&self) -> bool {
        !self
            .inner
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .owners
            .is_empty()
    }

    pub(crate) fn storage_failed(&self) -> bool {
        self.inner
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .storage_failed
    }

    pub(crate) async fn wait_for_cleanup(&self) -> Result<()> {
        let handoff = tokio::time::Instant::now() + CLEANUP_IDLE;
        loop {
            let changed = self.inner.changed.notified();
            let until = self
                .inner
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .owners
                .values()
                .map(|control| control.clock.shutdown_until(handoff))
                .min();
            let Some(until) = until else {
                ensure!(
                    !self.storage_failed(),
                    "Windows shell storage cleanup failed"
                );
                return Ok(());
            };
            ensure!(
                tokio::time::Instant::now() < until,
                "Windows shell cleanup remains unconfirmed; ownership is retained"
            );
            let _ = tokio::time::timeout_at(until, changed).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuru_platform::fs::{NameRetention, Privacy};

    #[tokio::test]
    async fn confirmed_shell_releases_hold_and_registration_before_returning() {
        struct Hold(Arc<AtomicBool>);
        impl Drop for Hold {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }
        crate::shell_warmup::warm_up_stock_powershell_engine()
            .await
            .unwrap();
        for succeeds in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let directory = Arc::new(
                Directory::open(root.path(), Privacy::Inherited, NameRetention::Pinned).unwrap(),
            );
            let path = if succeeds {
                root.path().to_owned()
            } else {
                root.path().join("absent")
            };
            let released = Arc::new(AtomicBool::new(false));
            let hold: InvocationHold = Arc::new(Hold(released.clone()));
            let registry = ShellRegistry::new();
            crate::test_support::completion_on_wake(
                async move {
                    let result = registry
                        .execute(
                            directory,
                            Request {
                                path,
                                source: "[Console]::Write('complete')".into(),
                                launch: Launch::Unrestricted,
                            },
                            Limit::Total(crate::IO_TIMEOUT),
                            None,
                            Some(hold),
                        )
                        .await;
                    ensure!(
                        result.is_ok() == succeeds,
                        "unexpected native shell result: {result:?}"
                    );
                    ensure!(
                        released.load(Ordering::Acquire),
                        "shell returned before hold release"
                    );
                    ensure!(
                        registry.inner.state.lock().unwrap().owners.is_empty(),
                        "shell returned before registration release"
                    );
                    Ok(())
                },
                crate::IO_TIMEOUT + CLEANUP_IDLE * 2,
            )
            .await
            .unwrap();
        }
    }
}
