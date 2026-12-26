use super::{MAX_REQUEST, Plan, Request, cancel};
use crate::cli::finish;
use anyhow::{Context, Result, ensure};
use kuru_platform::fs::Directory;
use std::{io::Write, path::Path, sync::Arc};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use uuid::Uuid;

#[cfg(windows)]
use kuru_platform::windows::process::NativeChild as Child;
#[cfg(unix)]
use std::process::Child;

pub(crate) struct Background {
    child: Child,
    id: Uuid,
}

// Both handshakes must check the retained handles. Reopening their path
// names would lose the identity captured during command admission.
async fn check_directories(root: &Arc<Directory>, state: &Arc<Directory>) -> Result<()> {
    let root = root.clone();
    let state = state.clone();
    tokio::task::spawn_blocking(move || {
        root.revalidate()?;
        state.revalidate()
    })
    .await??;
    Ok(())
}

/// Send the request and confirm the worker's answer. `None` means that another
/// launch changed the stored definition meanwhile, so no dream is owed.
pub(super) async fn hand_over(
    request: &[u8],
    input: &mut (impl AsyncWrite + Unpin),
    output: &mut (impl AsyncRead + Unpin),
    root: &Arc<Directory>,
    state: &Arc<Directory>,
) -> Result<Option<Uuid>> {
    input.write_u32(u32::try_from(request.len())?).await?;
    input.write_all(request).await?;
    input.flush().await?;
    let mut bytes = [0; 16];
    output.read_exact(&mut bytes).await?;
    let id = Uuid::from_bytes(bytes);
    if id.is_nil() {
        return Ok(None);
    }
    check_directories(root, state).await?;
    input.write_u8(1).await?;
    input.flush().await?;
    ensure!(
        output.read_u8().await? == 1,
        "exit dream admission unconfirmed"
    );
    Ok(Some(id))
}

impl Plan {
    pub(crate) async fn launch(
        self,
        root: &Arc<Directory>,
        state: &Arc<Directory>,
        login: Option<[u8; 32]>,
        generation: &str,
    ) -> Result<Option<Background>> {
        let request = serde_json::to_vec(&Request {
            plan: self,
            workspace: root.identity().to_bytes(),
            state: state.identity().to_bytes(),
            login,
            generation: generation.to_owned(),
        })?;
        ensure!(
            request.len() <= MAX_REQUEST,
            "exit dream handoff exceeds size limit"
        );
        check_directories(root, state).await?;
        let mut child = spawn(root.path(), state.path()).await?;
        let admission = async {
            #[cfg(unix)]
            let (mut input, mut output) = (
                tokio::process::ChildStdin::from_std(child.stdin.take().context("worker input")?)?,
                tokio::process::ChildStdout::from_std(
                    child.stdout.take().context("worker output")?,
                )?,
            );
            #[cfg(windows)]
            let (mut input, mut output) = (
                child.take_stdin().context("worker input")?,
                child.take_stdout().context("worker output")?,
            );
            hand_over(&request, &mut input, &mut output, root, state).await
        }
        .await;
        settle(admission, child).await
    }
}

async fn settle(admission: Result<Option<Uuid>>, child: Child) -> Result<Option<Background>> {
    match admission {
        Ok(Some(id)) => Ok(Some(Background { child, id })),
        // The worker still has to close its memory. Like a running dream, it
        // finishes by itself and must not hold the answer or fail it.
        Ok(None) => Ok(None),
        Err(error) => finish(
            Err(error.context("exit dream admission failed after the turn was saved")),
            reap(child).await,
            "exit dream worker",
        ),
    }
}

impl Background {
    /// Keep control until the original command has delivered its result. A
    /// foreground signal or failed output still cancels and awaits cleanup.
    pub(crate) async fn finish(mut self, result: Result<()>) -> Result<()> {
        if let Some(status) = self.child.try_wait()? {
            return finish(
                result,
                status.success().then_some(()).context("exit dream failed"),
                "exit dream",
            );
        }
        if result.is_err() {
            let cancelled = cancel(self.id).await;
            let cleanup = finish(cancelled, reap(self.child).await, "exit dream worker");
            return finish(result, cleanup, "exit dream");
        }
        let id = self.id;
        let _ = tokio::task::spawn_blocking(move || {
            let _ = writeln!(
                std::io::stderr().lock(),
                "Exit dream still finishing. Cancel with `kuru cancel-dream {id}`."
            );
        })
        .await;
        Ok(())
    }
}

#[cfg(unix)]
async fn spawn(root: &Path, state: &Path) -> Result<Child> {
    let mut command = std::process::Command::new(kuru_platform::running_executable()?);
    command
        .current_dir(root)
        .arg("--internal-exit-dream")
        .arg(state);
    Ok(kuru_platform::unix::spawn_piped(command)?)
}

#[cfg(windows)]
async fn spawn(root: &Path, state: &Path) -> Result<Child> {
    use kuru_platform::windows::process::{Console, Lifetime, NativeSpawnSpec, Stdio};
    let mut command = NativeSpawnSpec::new(kuru_platform::running_executable()?, root.to_owned());
    command.args = vec!["--internal-exit-dream".into(), state.into()];
    command.environment = std::env::vars_os().collect();
    command.lifetime = Lifetime::IndependentService;
    command.console = Console::PrivateHidden;
    command.stdin = Stdio::Pipe;
    command.stdout = Stdio::Pipe;
    Ok(command.spawn().await?)
}

async fn reap(mut child: Child) -> Result<()> {
    #[cfg(unix)]
    tokio::task::spawn_blocking(move || child.wait()).await??;
    #[cfg(windows)]
    child.wait(kuru_memory::service::HANDSHAKE_TIMEOUT).await?;
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_worker_that_owes_no_dream_does_not_hold_the_answer() -> Result<()> {
        kuru_memory::test_support::closing(async {
            // `cat` keeps running until its input closes.
            let mut worker = kuru_platform::unix::spawn_piped(std::process::Command::new("cat"))?;
            let running = worker.stdin.take();
            let settled = tokio::time::timeout(
                kuru_memory::service::HANDSHAKE_TIMEOUT,
                settle(Ok(None), worker),
            )
            .await;
            drop(running);
            ensure!(
                settled.context("waited for the worker to exit")??.is_none(),
                "a dream is still owed"
            );
            Ok(())
        })
        .await
    }
}
