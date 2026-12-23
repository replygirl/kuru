use super::{MAX_REQUEST, Plan, Request, cancel};
use crate::cli::finish;
use anyhow::{Context, Result, ensure};
use kuru_platform::fs::Directory;
use std::{io::Write, path::Path};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

#[cfg(windows)]
use kuru_platform::windows::process::NativeChild as Child;
#[cfg(unix)]
use std::process::Child;

pub(crate) struct Background {
    child: Child,
    id: Uuid,
}

impl Plan {
    pub(crate) async fn launch(
        self,
        root: &Directory,
        state: &Directory,
        login: Option<[u8; 32]>,
        generation: &str,
    ) -> Result<Background> {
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
        // blocking-review: Check the retained workspace immediately before child launch.
        root.revalidate()?;
        // blocking-review: Check the retained private directory at the same launch boundary.
        state.revalidate()?;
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
            input.write_u32(u32::try_from(request.len())?).await?;
            input.write_all(&request).await?;
            input.flush().await?;
            let mut bytes = [0; 16];
            output.read_exact(&mut bytes).await?;
            // blocking-review: Reject workspace replacement before authorizing the admitted child.
            root.revalidate()?;
            // blocking-review: Send final approval only while the captured state name still matches.
            state.revalidate()?;
            input.write_u8(1).await?;
            input.flush().await?;
            ensure!(
                output.read_u8().await? == 1,
                "exit dream admission unconfirmed"
            );
            Ok::<_, anyhow::Error>(Uuid::from_bytes(bytes))
        }
        .await;
        match admission {
            Ok(id) => Ok(Background { child, id }),
            Err(error) => finish(
                Err(error.context("exit dream admission failed after the turn was saved")),
                reap(child).await,
                "exit dream worker",
            ),
        }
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
