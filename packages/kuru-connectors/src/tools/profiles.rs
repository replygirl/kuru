//! The shell operation is already permission-checked and immutable here.
//! Only a new, operation-scoped human answer can widen its authority.

use super::{
    ApprovalSender, NativeTool, PermissionInvocation, PermissionSelector, ProjectedShellDiagnostic,
    ShellSelection, ToolHost,
};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod native;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) use native::Reservation;
#[cfg(windows)]
pub(crate) mod windows;
#[cfg(windows)]
use windows as native;

/// Owned by one foreground dispatch. Cancellation may collect a completed
/// result, but must never advance an approval or launch a second process.
#[derive(Default)]
pub struct ShellReview {
    launched: AtomicBool,
    cancelled: AtomicBool,
}

impl ShellReview {
    pub fn collect_on_cancel<F: Future>(
        &self,
        dispatch: std::pin::Pin<&mut F>,
    ) -> Option<F::Output> {
        self.cancelled.store(true, Ordering::Relaxed);
        if !self.launched.load(Ordering::Relaxed) {
            return None;
        }
        // Poll exactly once. Missing readiness still drops the native
        // caller. A proven setup refusal has no effects to retain.
        futures::FutureExt::now_or_never(dispatch).filter(|_| self.launched.load(Ordering::Relaxed))
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SetupRefused(pub(crate) &'static str);

impl std::fmt::Display for SetupRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for SetupRefused {}

#[derive(Default)]
pub(crate) enum Launch {
    #[default]
    Unrestricted,
    Once,
    Retry,
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    Restricted(Box<native::Boundary>),
}

impl Launch {
    pub(crate) fn note(&self) -> Option<&'static str> {
        match self {
            Self::Unrestricted => None,
            Self::Once => Some("unrestricted once"),
            Self::Retry => Some("unrestricted once after possible effects"),
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            Self::Restricted(boundary) => Some(boundary.selected.profile.name()),
        }
    }

    pub(crate) fn confined(&self) -> bool {
        match self {
            Self::Unrestricted | Self::Once | Self::Retry => false,
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            Self::Restricted(_) => true,
        }
    }
}

fn possible_denial(result: &Value) -> bool {
    result["success"] == false
        && result["stderr"].as_str().is_some_and(|message| {
            let message = message.to_ascii_lowercase();
            [
                "permission denied",
                #[cfg(windows)]
                "access is denied",
                #[cfg(windows)]
                "unauthorizedaccessexception",
                "operation not permitted",
                "read-only file system",
            ]
            .iter()
            .any(|reason| message.contains(reason))
        })
}

async fn invoke<F: Future<Output = Result<Value>> + Send>(
    operation: &mut impl FnMut(Launch) -> F,
    launch: Launch,
) -> Result<Value> {
    let note = launch.note();
    match (note, operation(launch).await) {
        (Some(note), Ok(mut value)) => {
            value["kuru_shell"] = json!(note);
            Ok(value)
        }
        (Some(note), Err(error)) if !error.is::<SetupRefused>() => {
            let label = format!("Kuru shell request · {note}");
            if let Some(diagnostic) = error.downcast_ref::<ProjectedShellDiagnostic>() {
                return Err(ProjectedShellDiagnostic(format!("{label}\n{diagnostic}")).into());
            }
            Err(error.context(label))
        }
        (_, result) => result,
    }
}

impl ToolHost {
    fn selected_launch(&self, selected: ShellSelection) -> Result<Launch> {
        if !selected.profile.restricted() {
            return Ok(Launch::Unrestricted);
        }
        #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
        {
            native::Boundary::checked(self, selected)
                .map(Box::new)
                .map(Launch::Restricted)
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        Err(SetupRefused("OS enforcement unavailable").into())
    }

    pub(super) async fn checked_shell<F: Future<Output = Result<Value>> + Send>(
        &self,
        tool: NativeTool,
        args: &Value,
        selection: Option<ShellSelection>,
        approval: Option<&ApprovalSender>,
        review: Option<&ShellReview>,
        mut operation: impl FnMut(Launch) -> F,
    ) -> Result<Value> {
        let selected = selection.context("shell selection missing at dispatch")?;
        self.permissions.check_shell(selected)?;
        let result = match self.selected_launch(selected) {
            Ok(launch) => {
                if let Some(review) = review {
                    review.launched.store(true, Ordering::Relaxed);
                }
                invoke(&mut operation, launch).await
            }
            Err(error) => Err(error),
        };
        let reason = match &result {
            Err(error) if let Some(cause) = error.downcast_ref::<SetupRefused>() => Some(*cause),
            // A program can manufacture its own stderr. It can never
            // authorize a retry or supply the text of our warning.
            Ok(output)
                if approval.is_some()
                    && selected.profile.restricted()
                    && possible_denial(output) =>
            {
                None
            }
            _ => return result,
        };
        if reason.is_some()
            && let Some(review) = review
        {
            review.launched.store(false, Ordering::Relaxed);
        }
        let mut approval = std::pin::pin!(async {
            let invocation =
                PermissionInvocation::new(PermissionSelector::native(tool), None, args)?;
            if !self
                .permissions
                .unrestricted_once(&invocation, selected, approval, reason.map(|cause| cause.0))
                .await?
            {
                return Ok::<_, anyhow::Error>(false);
            }
            self.files.check_root().await?;
            self.permissions.check_shell(selected)?;
            Ok(true)
        });
        let approved = std::future::poll_fn(|cx| {
            if review.is_some_and(|review| review.cancelled.load(Ordering::Relaxed)) {
                std::task::Poll::Ready(Ok(false))
            } else {
                approval.as_mut().poll(cx)
            }
        })
        .await;
        let launch = match (reason, approved) {
            (Some(_), Ok(true)) => Launch::Once,
            (None, Ok(true)) => Launch::Retry,
            // A declined or invalidated retry cannot erase an earlier exit.
            (None, _) => return result,
            (Some(reason), Ok(false)) => bail!(
                "Kuru shell · {}\n{reason} · command never started",
                selected.profile
            ),
            (Some(_), Err(error)) => return Err(error),
        };
        if let Some(review) = review {
            review.launched.store(true, Ordering::Relaxed);
        }
        invoke(&mut operation, launch).await
    }
}
