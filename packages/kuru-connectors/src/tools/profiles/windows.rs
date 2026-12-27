//! The worker owns the launch and every admitted request. The console and
//! the file protocol are separate streams. Readiness precedes user source.
use super::{SetupRefused, ShellSelection, ToolHost};
use crate::{
    permissions::PermissionService,
    tools::{FileTools, windows_shell_environment},
    windows_shell::Control,
};
use anyhow::{Context, Result, ensure};
use files::{Files, MAX_DATA};
use kuru_platform::windows::{
    pipe::Pipe,
    process::{BootstrapStorage, NativeSpawnSpec},
};
use std::{
    ffi::OsString,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

mod files;
#[cfg(test)]
mod tests;

pub(crate) struct Boundary {
    pub(super) selected: ShellSelection,
    permissions: Arc<PermissionService>,
    workspace: FileTools,
    user_config: Option<PathBuf>,
    files: Files,
    pub(crate) bootstrap: Option<BootstrapStorage>,
}

impl Boundary {
    pub(super) fn checked(host: &ToolHost, selected: ShellSelection) -> Result<Self> {
        if host.files.exclusion.is_none() {
            return Err(SetupRefused("Windows private state boundary unavailable").into());
        }
        Ok(Self {
            selected,
            permissions: host.permissions.clone(),
            workspace: host.files.clone(),
            user_config: host.shell_user_config.clone(),
            files: Files::default(),
            bootstrap: None,
        })
    }

    pub(crate) fn internet(&self) -> bool {
        self.permissions.shell_config().network
    }

    pub(crate) fn spec(
        &mut self,
        program: PathBuf,
        args: Vec<OsString>,
        system: &Path,
    ) -> Result<NativeSpawnSpec> {
        self.reserve()?;
        let windows = system.parent().context("missing system parent")?;
        let drive = windows
            .components()
            .next()
            .context("missing system drive")?;
        // Never pass a live directory handle or working directory into an
        // untrusted process. Relative file commands have a logical location.
        let mut spec = NativeSpawnSpec::new(program, system.to_owned());
        spec.args = args;
        spec.environment = windows_shell_environment([], system)?;
        let temporary: OsString = self.files.temp().map(Into::into).unwrap_or_else(|| {
            // No workspace scratch directory is created for read-only use.
            std::env::temp_dir()
                .join(format!("kuru-shell-{}", uuid::Uuid::new_v4()))
                .into()
        });
        spec.environment.extend([
            ("SystemDrive".into(), drive.as_os_str().into()),
            ("PATH".into(), system.as_os_str().into()),
            ("KURU_WORKSPACE".into(), self.files.workspace().into()),
            ("KURU_SCRATCH".into(), temporary.clone()),
            ("PSModuleAnalysisCachePath".into(), "nul".into()),
        ]);
        for name in ["HOME", "USERPROFILE", "APPDATA", "TEMP", "TMP"] {
            spec.environment.push((name.into(), temporary.clone()));
        }
        for name in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(value) = std::env::var_os(name) {
                spec.environment.push((name.into(), value));
            }
        }
        Ok(spec)
    }

    pub(crate) fn release(&mut self) -> Result<()> {
        // A failed startup still owns its profile through Job settlement.
        let retired = self
            .bootstrap
            .take()
            .map(|mut storage| storage.retire())
            .transpose();
        self.files.release()?;
        retired?;
        Ok(())
    }
}

// No command, path or argument is interpolated into the bootstrap. The
// inherited handle numbers are assigned by the native launcher. Only the
// fixed prelude can run before the worker sends the final release byte.
pub(crate) const BOOTSTRAP: &str = concat!(
    r#"
$KuruPreference = $ErrorActionPreference
$ErrorActionPreference = 'Stop'
$script:KuruReader = [IO.BinaryReader]::new([IO.Pipes.AnonymousPipeClientStream]::new([IO.Pipes.PipeDirection]::In, $env:KURU_REPLY))
$script:KuruWriter = [IO.BinaryWriter]::new([IO.Pipes.AnonymousPipeClientStream]::new([IO.Pipes.PipeDirection]::Out, $env:KURU_REQUEST))
$env:KURU_REPLY = $null
$env:KURU_REQUEST = $null
$env:LOCALAPPDATA = $env:KURU_SCRATCH
$env:TEMP = $env:KURU_SCRATCH
$env:TMP = $env:KURU_SCRATCH
"#,
    include_str!("windows/files.ps1"),
    r#"
if ($PWD.Path -cne $env:KURU_WORKSPACE) { throw 'Workspace initialization failed.' }
$script:KuruWriter.Write([byte]1)
$script:KuruWriter.Flush()
$length = $script:KuruReader.ReadUInt32()
if ($length -gt 1MB) { throw 'Invalid source size.' }
$body = $script:KuruReader.ReadBytes([int]$length)
if ($body.Length -ne $length -or $script:KuruReader.ReadByte() -ne 1) { throw 'Incomplete source.' }
$ErrorActionPreference = $KuruPreference
. ([scriptblock]::Create($script:KuruUtf8.GetString($body)))
"#
);

pub(crate) struct Channel {
    pub(crate) requests: Pipe,
    pub(crate) replies: Pipe,
}

impl Channel {
    pub(crate) async fn start(
        &mut self,
        boundary: &mut Boundary,
        control: &Control,
        command: &str,
        job: Option<&crate::jobs::Job>,
    ) -> Result<()> {
        let storage = boundary
            .bootstrap
            .as_mut()
            .context("missing bootstrap storage")?;
        let recheck = || -> Result<()> {
            control.check_launch()?;
            // blocking-review: Only the fixed bootstrap has run. Retire its
            // own fresh storage, then check absence again before release.
            storage
                .retire()
                .map_err(|_| SetupRefused("Windows bootstrap storage could not be retired"))?;
            // blocking-review: The retained owner revalidates its pinned local directories.
            boundary
                .files
                .ready()
                .map_err(|_| SetupRefused("Windows shell roots changed"))?;
            boundary
                .permissions
                .check_shell(boundary.selected)
                .map_err(|_| SetupRefused("Windows shell selection changed before execution"))?;
            control.check_launch()
        };
        send_source(&mut self.requests, &mut self.replies, command, job, recheck).await
    }

    pub(crate) async fn serve(&mut self, boundary: &Boundary, control: &Control) -> Result<()> {
        while let Some((op, path, data)) = request(&mut self.requests).await? {
            control.check_launch()?;
            // blocking-review: One bounded operation on local retained roots,
            // serialized on this command's dedicated native owner thread.
            let outcome = boundary
                .files
                .checked(op, &path, &data, || control.check_launch());
            control.check_launch()?;
            let (status, bytes) = match outcome {
                Ok(result) => (1, result),
                Err(error)
                    if error
                        .downcast_ref::<std::io::Error>()
                        .is_some_and(|e| e.kind() == ErrorKind::NotFound) =>
                {
                    (2, Vec::new())
                }
                Err(_) => (0, Vec::new()),
            };
            self.replies.write_u8(status).await?;
            self.replies.write_u32_le(bytes.len() as u32).await?;
            self.replies.write_all(&bytes).await?;
            self.replies.flush().await?;
        }
        Ok(())
    }
}

pub(crate) async fn send_source(
    requests: &mut (impl AsyncRead + Unpin),
    replies: &mut (impl AsyncWrite + Unpin),
    command: &str,
    job: Option<&crate::jobs::Job>,
    mut recheck: impl FnMut() -> Result<()>,
) -> Result<()> {
    let bootstrap = SetupRefused("Windows PowerShell isolation or module startup unavailable");
    if command.len() > MAX_DATA {
        return Err(SetupRefused("Windows shell source exceeds 1 MiB").into());
    }
    if requests.read_u8().await.map_err(|_| bootstrap)? != 1 {
        return Err(bootstrap.into());
    }
    recheck()?;
    replies
        .write_u32_le(command.len() as u32)
        .await
        .map_err(|_| bootstrap)?;
    replies
        .write_all(command.as_bytes())
        .await
        .map_err(|_| bootstrap)?;
    replies.flush().await.map_err(|_| bootstrap)?;
    recheck()?;
    // Beyond this point a failed write may still have released the
    // command. Never convert it into a pre-execution retry opportunity.
    if let Some(job) = job {
        job.releasing();
    }
    replies.write_u8(1).await?;
    replies.flush().await?;
    Ok(())
}

async fn request(reader: &mut (impl AsyncRead + Unpin)) -> Result<Option<(u8, String, Vec<u8>)>> {
    let mut op = [0u8];
    if reader.read(&mut op).await? == 0 {
        return Ok(None);
    }
    ensure!(matches!(op[0], 1..=8), "invalid operation");
    let count = reader.read_u32_le().await? as usize;
    ensure!((1..=32768).contains(&count), "invalid path length");
    let mut path = vec![0; count];
    reader.read_exact(&mut path).await?;
    let path = String::from_utf8(path)?;
    let count = reader.read_u32_le().await? as usize;
    ensure!(
        count <= MAX_DATA && (count == 0 || matches!(op[0], 4..=6)),
        "invalid data length"
    );
    let mut data = vec![0; count];
    reader.read_exact(&mut data).await?;
    Ok(Some((op[0], path, data)))
}
