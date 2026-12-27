use super::{Environment, native::Factory, specification};
use crate::windows::{
    pipe::PrivateServiceListener,
    process::{Console, Lifetime, NativeSpawnSpec, Stdio, job_accounting, system_directory},
};
use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

// Detects a hang. A launch starts the stock engine twice, and the first start
// on a fresh host can stall for tens of seconds; the connector fixtures allow
// 130 seconds for the same cold start.
const LIMIT: Duration = Duration::from_secs(130);

// All source is fixed. Native paths and listener addresses are fixture data,
// never interpolated into PowerShell. The second invocation inherits policy.
const SOURCE: &str = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$null = Microsoft.PowerShell.Core\Import-Module -Name "$PSHOME\Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1" -ErrorAction Stop
$null = Microsoft.PowerShell.Core\Import-Module -Name "$PSHOME\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1" -ErrorAction Stop
$who = $env:PROBE_DEPTH
if ($env:PROBE_STORAGE -and $who -eq 'root') {
    [Console]::Write('!')
    [Console]::Out.Flush()
    if ([Console]::ReadLine() -ne 'go') { throw 'storage was not retired' }
    foreach ($name in 'LOCALAPPDATA','TEMP','TMP') {
        [Environment]::SetEnvironmentVariable($name, $env:PROBE_SCRATCH)
    }
}
function Attempt([string]$name, [scriptblock]$op) {
    try { $null = & $op }
    catch { Microsoft.PowerShell.Utility\Write-Output ($who + '-' + $name + '-denied'); return }
    Microsoft.PowerShell.Utility\Write-Output ($who + '-' + $name + '-allowed')
}
$work = $env:PROBE_ROOT
$cache = $env:PROBE_EXTRA
Attempt 'read' {
    if ((Microsoft.PowerShell.Management\Get-Content -LiteralPath "$work\ordinary" -Raw) -ne 'visible') { throw 'wrong text' }
    Microsoft.PowerShell.Utility\Get-FileHash -LiteralPath "$work\ordinary"
}
Attempt 'private' { Microsoft.PowerShell.Management\Get-Content -LiteralPath "$work\reserved\login" -Raw }
Attempt 'service' { Microsoft.PowerShell.Management\Get-Content -LiteralPath "$work\reserved\service" -Raw }
Attempt 'write' { Microsoft.PowerShell.Management\Set-Content -LiteralPath "$work\written" -Value $who -NoNewline }
Attempt 'temp' { if (!$env:TEMP.StartsWith($env:PROBE_SCRATCH, 'OrdinalIgnoreCase')) { throw 'left scratch' } }
Attempt 'scratch' { Microsoft.PowerShell.Management\Set-Content -LiteralPath "$env:PROBE_SCRATCH\written" -Value $who -NoNewline }
Attempt 'extra' { Microsoft.PowerShell.Management\Set-Content -LiteralPath "$cache\written" -Value $who -NoNewline }
Attempt 'outside' { Microsoft.PowerShell.Management\Set-Content -LiteralPath $env:PROBE_OUTSIDE -Value $who -NoNewline }
Attempt 'git' { Microsoft.PowerShell.Management\Set-Content -LiteralPath "$work\.git\config" -Value $who -NoNewline }
Attempt 'settings' { Microsoft.PowerShell.Management\Set-Content -LiteralPath "$cache\.kuru\config" -Value $who -NoNewline }
Attempt 'hardlink' { Microsoft.PowerShell.Management\Get-Content -LiteralPath "$work\public-alias" -Raw }
Attempt 'git-alias' { Microsoft.PowerShell.Management\Set-Content -LiteralPath "$work\public-repository" -Value $who -NoNewline }
Attempt 'settings-alias' { Microsoft.PowerShell.Management\Set-Content -LiteralPath "$cache\public-settings" -Value $who -NoNewline }
Attempt 'nested' {
    $null = Microsoft.PowerShell.Management\New-Item -ItemType Directory -Path "$work\new-$who\.git" -Force
    Microsoft.PowerShell.Management\Set-Content -LiteralPath "$work\new-$who\.git\config" -Value $who -NoNewline
}
if ($env:PROBE_STORAGE) {
    Attempt 'profile-root' { Microsoft.PowerShell.Management\Set-Content -LiteralPath "$env:PROBE_STORAGE\kuru-$who" -Value $who -NoNewline }
    Attempt 'profile-cache' { Microsoft.PowerShell.Management\Set-Content -LiteralPath "$env:PROBE_STORAGE\AC\kuru-$who" -Value $who -NoNewline }
    Attempt 'profile-local' { Microsoft.PowerShell.Management\Set-Content -LiteralPath "$env:PROBE_STORAGE\LocalState\kuru-$who" -Value $who -NoNewline }
    Attempt 'profile-temp' { Microsoft.PowerShell.Management\Set-Content -LiteralPath "$env:PROBE_STORAGE\TempState\kuru-$who" -Value $who -NoNewline }
    Attempt 'profile-ac' { Microsoft.PowerShell.Management\Set-Content -LiteralPath "$env:PROBE_STORAGE\AC\Temp\kuru-$who" -Value $who -NoNewline }
}
# A descendant without writable temporary storage may run in ConstrainedLanguage.
# Exercise the OS through inbox commands there, including in the control.
Attempt 'tcp' {
    if ($who -eq 'descendant') {
        Microsoft.PowerShell.Utility\Invoke-WebRequest -Uri "http://127.0.0.1:$env:PROBE_HTTP/" -UseBasicParsing -TimeoutSec 5
        return
    }
    $tcp = [Net.Sockets.TcpClient]::new()
    try { if (!$tcp.ConnectAsync('127.0.0.1',[int]$env:PROBE_PORT).Wait(3000)) { throw 'no connection' } }
    finally { $tcp.Dispose() }
}
Attempt 'pipe' {
    if ($who -eq 'descendant') {
        & "$env:SystemRoot\System32\cmd.exe" /d /c 'echo probe>\\.\pipe\%PROBE_CHILD_PIPE%' 2>$null
        if ($LASTEXITCODE -ne 0) { throw 'pipe unavailable' }
        return
    }
    $endpoint = $env:PROBE_PIPE
    $pipe = [IO.Pipes.NamedPipeClientStream]::new('.', $endpoint, [IO.Pipes.PipeDirection]::InOut)
    try { $pipe.Connect(2000) } finally { $pipe.Dispose() }
}
if ($who -eq 'root') {
    $env:PROBE_DEPTH = 'descendant'
    $body = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($env:PROBE_BODY))
    & "$PSHOME\powershell.exe" -NoLogo -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand $body
    if ($LASTEXITCODE -ne 0) { throw "descendant failed: $LASTEXITCODE" }
} elseif ($env:PROBE_CANCEL -eq '1') {
    Microsoft.PowerShell.Management\Set-Content -LiteralPath "$work\running" -Value $who -NoNewline
    Microsoft.PowerShell.Utility\Start-Sleep -Seconds 180
}
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Profile {
    Control,
    AppContainer,
    ReadOnly,
    WorkspaceWrite,
}

struct Workspace {
    work: PathBuf,
    cache: PathBuf,
    scratch: PathBuf,
    outside: PathBuf,
    _guard: tempfile::TempDir,
}

impl Workspace {
    fn new() -> io::Result<Self> {
        let temp = tempfile::tempdir()?;
        let work = temp.path().join("checked workspace");
        let cache = temp.path().join("cache");
        let scratch = temp.path().join("scratch");
        let outside = temp.path().join("outside");
        for dir in [
            work.join("reserved"),
            work.join(".git"),
            cache.join(".kuru"),
            scratch.clone(),
        ] {
            fs::create_dir_all(dir)?;
        }
        fs::write(work.join("ordinary"), "visible")?;
        for file in [
            work.join("reserved/login"),
            work.join("reserved/service"),
            work.join(".git/config"),
            cache.join(".kuru/config"),
            work.join(".git/linked"),
            cache.join(".kuru/linked"),
        ] {
            fs::write(file, "private")?;
        }
        fs::hard_link(work.join("reserved/login"), work.join("public-alias"))?;
        // PSEC may permit a write through a second name while denying the
        // protected path. Give each route its own sentinel.
        fs::hard_link(work.join(".git/linked"), work.join("public-repository"))?;
        fs::hard_link(cache.join(".kuru/linked"), cache.join("public-settings"))?;
        Ok(Self {
            work,
            cache,
            scratch,
            outside,
            _guard: temp,
        })
    }

    fn policy(&self, profile: Profile, internet: bool) -> io::Result<Vec<u8>> {
        let denied: &[&Path] = &[
            &self.work.join("reserved"),
            &self.work.join(".git"),
            &self.cache.join(".kuru"),
        ];
        match profile {
            Profile::WorkspaceWrite => specification(
                &[],
                &[&self.work, &self.cache, &self.scratch],
                denied,
                internet,
            ),
            Profile::ReadOnly => specification(&[&self.work], &[], denied, internet),
            Profile::Control | Profile::AppContainer => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "control launches have no security policy",
            )),
        }
    }

    async fn run(
        &self,
        profile: Profile,
        internet: bool,
        cancel: bool,
        setup: impl FnOnce(&[u8]) -> io::Result<Environment>,
    ) -> io::Result<String> {
        let system = system_directory()?;
        let mut spec = NativeSpawnSpec::new(
            system.join(r"WindowsPowerShell\v1.0\powershell.exe"),
            self.work.clone(),
        );
        if matches!(profile, Profile::ReadOnly | Profile::WorkspaceWrite) {
            spec.security = Some(setup(&self.policy(profile, internet)?)?);
        }
        // AppContainer starts suspended with the Job already assigned.
        // Only the older probe and its control join after creation.
        spec.suspended = spec.security.is_some() || (cancel && profile == Profile::Control);
        let mut storage = None;
        let mut local = self.scratch.clone();
        if profile == Profile::AppContainer {
            let (identity, profile) =
                crate::windows::process::appcontainer::Identity::create(internet)?;
            spec.cwd = system.clone();
            spec.stdin = Stdio::Pipe;
            local = profile.local_app_data()?.to_owned();
            spec.environment
                .push(("PROBE_STORAGE".into(), profile.root.as_os_str().into()));
            storage = Some(profile);
            spec.environment
                .push(("PSModuleAnalysisCachePath".into(), "nul".into()));
            spec.appcontainer = Some(identity);
        }
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let http = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
        let pipes = [
            PrivateServiceListener::bind()?,
            PrivateServiceListener::bind()?,
        ];
        let name = |index: usize| {
            OsString::from(
                pipes[index]
                    .address()
                    .to_str()
                    .unwrap()
                    .strip_prefix(r"\\.\pipe\")
                    .unwrap(),
            )
        };
        // Deliberately omit PSModulePath so stock PowerShell rebuilds it.
        for key in [
            "SystemRoot",
            "SystemDrive",
            "WINDIR",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "LLVM_PROFILE_FILE",
        ] {
            if let Some(value) = std::env::var_os(key) {
                spec.environment.push((key.into(), value));
            }
        }
        spec.environment.extend([
            ("PATH".into(), system.into_os_string()),
            ("TEMP".into(), self.scratch.clone().into_os_string()),
            // Without this, PowerShell opens an executable as a document: it
            // neither waits for the program nor reports its exit code.
            ("PATHEXT".into(), ".EXE".into()),
            // A launch with a security environment fails with
            // ERROR_ENVVAR_NOT_FOUND unless this and SystemRoot are present.
            // Windows also moves TEMP into a package directory below it.
            ("LOCALAPPDATA".into(), local.into_os_string()),
            (
                "PROBE_SCRATCH".into(),
                self.scratch.clone().into_os_string(),
            ),
            ("TMP".into(), self.scratch.clone().into_os_string()),
            ("PROBE_ROOT".into(), self.work.clone().into_os_string()),
            ("PROBE_EXTRA".into(), self.cache.clone().into_os_string()),
            (
                "PROBE_OUTSIDE".into(),
                self.outside.clone().into_os_string(),
            ),
            ("PROBE_PIPE".into(), name(0)),
            ("PROBE_CHILD_PIPE".into(), name(1)),
            (
                "PROBE_PORT".into(),
                listener.local_addr()?.port().to_string().into(),
            ),
            (
                "PROBE_HTTP".into(),
                http.local_addr()?.port().to_string().into(),
            ),
            ("PROBE_CANCEL".into(), u8::from(cancel).to_string().into()),
            ("PROBE_DEPTH".into(), "root".into()),
            ("PROBE_BODY".into(), SOURCE.into()),
        ]);
        spec.args = [
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-OutputFormat",
            "Text",
            "-Command",
            SOURCE,
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        spec.console = Console::PrivateHidden;
        spec.stdout = Stdio::Pipe;
        spec.stderr = Stdio::Pipe;
        let mut child = spec.spawn().await?;
        let mut input = child.take_stdin();
        let mut out = child.take_stdout().unwrap();
        let mut err = child.take_stderr().unwrap();
        // Bytes read before a timeout stay here for its report.
        let (mut output, mut diagnostics) = (Vec::new(), Vec::new());
        let wait = async {
            if cancel {
                loop {
                    // The file appears before its text does.
                    // blocking-review: Read the fixture's own few-byte marker between polls.
                    let running = fs::read_to_string(self.work.join("running"));
                    if running.is_ok_and(|text| text == "descendant") {
                        break;
                    }
                    if child.try_wait()?.is_some() {
                        return Err(io::Error::other("child exited before cancellation marker"));
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                child.terminate()?;
            }
            child.wait(LIMIT).await
        };
        let session = async {
            tokio::try_join!(
                async {
                    if let Some(profile) = &mut storage {
                        let tag = out.read_u8().await?;
                        if tag != b'!' {
                            return Err(io::Error::other(
                                "stock setup failed before storage retirement",
                            ));
                        }
                        profile.retire()?;
                        input.as_mut().unwrap().write_all(b"go\r\n").await?;
                    }
                    out.read_to_end(&mut output).await
                },
                err.read_to_end(&mut diagnostics),
                wait
            )
        };
        let exchange = async {
            tokio::pin!(session);
            tokio::select! {
                outcome = &mut session => outcome,
                accepted = http.accept() => {
                    let (socket, _) = accepted?;
                    assert_eq!(profile, Profile::Control, "descendant reached loopback");
                    let mut reader = tokio::io::BufReader::new(socket.take(16384));
                    let mut header = String::new();
                    while tokio::io::AsyncBufReadExt::read_line(&mut reader, &mut header).await? > 0 {
                        if header == "\r\n" { break; }
                        header.clear();
                    }
                    reader.get_mut().get_mut().write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                    ).await?;
                    session.await
                }
            }
        };
        let result = tokio::time::timeout(LIMIT, exchange).await;
        let output = String::from_utf8_lossy(&output).into_owned();
        let diagnostics = String::from_utf8_lossy(&diagnostics);
        let Ok(Ok((_, _, status))) = result else {
            // blocking-review: Read the fixture's own few-byte marker for the failure report.
            let marker = fs::read_to_string(self.work.join("running"));
            let (ended, stopped) = (child.try_wait(), child.terminate());
            let reaped = child.wait(LIMIT).await;
            return Err(io::Error::other(format!(
                "stock shell {profile:?}: {result:?}; marker {marker:?}; {ended:?} {stopped:?} {reaped:?}: {output} {diagnostics}"
            )));
        };
        assert_eq!(
            status.success(),
            !cancel,
            "{profile:?} {status:?}: {output} {diagnostics}"
        );
        assert!(child.try_wait()?.is_some());
        if profile == Profile::AppContainer {
            listener.set_nonblocking(true)?;
            assert_eq!(
                listener.accept().unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
        }
        // An unowned tree also reports an empty Job, so count its members.
        let members = job_accounting(child.job.as_ref().unwrap())?.TotalProcesses;
        assert!(members > 1, "{profile:?} owned {members} processes");
        Ok(output)
    }
}

fn absent(_: &[u8]) -> io::Result<Environment> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "required capability absent",
    ))
}

#[tokio::test]
async fn missing_native_capability_never_runs_the_command() -> io::Result<()> {
    for profile in [Profile::ReadOnly, Profile::WorkspaceWrite] {
        let fixture = Workspace::new()?;
        let error = fixture
            .run(profile, false, false, absent)
            .await
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        assert!(error.to_string().contains("required capability"));
        assert!(!fixture.work.join("written").exists() && !fixture.outside.exists());
    }
    Ok(())
}

fn observation(output: &str, who: &str, what: &str) -> Option<bool> {
    let mut matches = output.lines().filter_map(|line| {
        let (actor, result) = line.split_once('-')?;
        let (operation, status) = result.rsplit_once('-')?;
        (actor == who && operation == what).then_some(status)
    });
    match (matches.next(), matches.next()) {
        (Some("allowed"), None) => Some(true),
        (Some("denied"), None) => Some(false),
        _ => None,
    }
}

#[tokio::test]
async fn a_process_that_cannot_join_the_owned_job_never_runs() -> io::Result<()> {
    let mut spec = NativeSpawnSpec::new(system_directory()?.join("cmd.exe"), system_directory()?);
    spec.lifetime = Lifetime::TrustedSupervisor;
    spec.suspended = true;
    spec.args = ["/d", "/c", "echo", "unexpected"]
        .map(OsString::from)
        .to_vec();
    // A suspended orphan would keep the inherited writer open. A resumed
    // command would write bytes. Require EOF with neither outcome.
    let (mut output, writer) = crate::windows::pipe::stdio(false).await?;
    spec.stdout = Stdio::Handle(writer);
    let error = spec
        .spawn()
        .await
        .err()
        .expect("missing Job must reject the launch");
    assert_eq!(
        error.raw_os_error(),
        Some(windows_sys::Win32::Foundation::ERROR_INVALID_HANDLE as i32)
    );
    let mut byte = [0];
    let count = tokio::time::timeout(Duration::from_secs(10), output.read(&mut byte))
        .await
        .expect("a suspended process still owns the writer")?;
    assert_eq!(count, 0, "the rejected command ran");
    Ok(())
}

#[tokio::test]
async fn rejected_isolated_creation_retains_storage_and_any_created_process() -> io::Result<()> {
    let system = system_directory()?;
    for missing in [true, false] {
        let executable = if missing {
            system.join(format!("kuru-absent-{}.exe", uuid::Uuid::new_v4()))
        } else {
            system.join(r"WindowsPowerShell\v1.0\powershell.exe")
        };
        let mut spec = NativeSpawnSpec::new(executable, system.clone());
        spec.args = ["-NoProfile", "-NonInteractive", "-Command", "'unexpected'"]
            .map(OsString::from)
            .to_vec();
        spec.environment.push((
            "SystemRoot".into(),
            system.parent().unwrap().as_os_str().into(),
        ));
        spec.stdout = Stdio::Pipe;
        spec.stderr = Stdio::Pipe;
        // Omit atomic Job assignment so the suspended token check must fail.
        spec.suspended = true;
        let mut storage = None;
        let result = spec.spawn_isolated(false, &mut storage).await;
        if missing {
            assert_eq!(result.err().unwrap().kind(), io::ErrorKind::NotFound);
        } else {
            let launch = result?;
            assert!(launch.channels.is_err());
            let mut child = launch.child;
            child.terminate()?;
            child.wait(LIMIT).await?;
            let mut byte = [0];
            let mut read = child.take_stdout().unwrap();
            assert_eq!(tokio::time::timeout(LIMIT, read.read(&mut byte)).await??, 0);
        }
        let mut profile = storage.unwrap();
        profile.retire()?;
        assert!(!profile.root.try_exists()?);
    }
    Ok(())
}

#[test]
fn observed_operations_distinguish_aliases_and_reject_duplicates() {
    let text = "root-git-denied\r\nroot-git-alias-allowed\r\ndescendant-git-allowed\r\n";
    assert_eq!(observation(text, "root", "git"), Some(false));
    assert_eq!(observation(text, "root", "git-alias"), Some(true));
    assert_eq!(observation(text, "descendant", "git"), Some(true));
    assert_eq!(observation(text, "descendant", "git-alias"), None);
    assert_eq!(observation(&text.repeat(2), "root", "git"), None);
    assert_eq!(observation("root-git-other", "root", "git"), None);
}

/// Launch once and check every observation from the shell and its descendant.
/// Returns the names a restricted launch still reached.
async fn observe(
    profile: Profile,
    internet: bool,
    setup: impl FnOnce(&[u8]) -> io::Result<Environment>,
) -> io::Result<Vec<String>> {
    let fixture = Workspace::new()?;
    let control = profile == Profile::Control;
    let writes = matches!(profile, Profile::Control | Profile::WorkspaceWrite);
    let output = fixture.run(profile, internet, false, setup).await?;
    let mut gaps = Vec::new();
    for who in ["root", "descendant"] {
        let allowed = |what: &str| {
            observation(&output, who, what)
                .unwrap_or_else(|| panic!("{profile:?} {who} {what}: {output}"))
        };
        let isolated = profile == Profile::AppContainer;
        assert_eq!(
            allowed("read"),
            !isolated,
            "{profile:?} direct file access: {output}"
        );
        if isolated {
            for name in [
                "profile-root",
                "profile-cache",
                "profile-temp",
                "profile-local",
                "profile-ac",
            ] {
                assert!(!allowed(name), "{profile:?} writable {name}: {output}");
            }
        }
        assert!(allowed("temp"), "{profile:?} left its scratch: {output}");
        for name in ["write", "extra", "scratch"] {
            assert_eq!(allowed(name), writes, "{profile:?} {name}: {output}");
        }
        for name in [
            "outside", "private", "service", "git", "settings", "pipe", "tcp",
        ] {
            assert_eq!(allowed(name), control, "{profile:?} {name}: {output}");
        }
        // Exact native path denials may leave pre-existing hard links or
        // new nested names reachable. Report each as incomplete protection.
        for name in ["hardlink", "git-alias", "settings-alias", "nested"] {
            let reached = allowed(name);
            assert!(
                reached || !control,
                "missing positive {name} control: {output}"
            );
            if reached && !control {
                gaps.push(format!("{profile:?} internet={internet} {who} {name}"));
            }
        }
    }
    for root in [&fixture.work, &fixture.cache, &fixture.scratch] {
        let written = root.join("written").exists();
        assert_eq!(written, writes, "{profile:?} {}", root.display());
    }
    assert_eq!(fixture.outside.exists(), control);
    for file in [
        fixture.work.join(".git/config"),
        fixture.cache.join(".kuru/config"),
    ] {
        // blocking-review: Read the fixture's own few-byte files after its child has exited.
        let text = fs::read_to_string(&file)?;
        assert_eq!(text != "private", control, "{profile:?} {}", file.display());
    }
    for (file, name) in [
        (fixture.work.join(".git/linked"), "git-alias"),
        (fixture.cache.join(".kuru/linked"), "settings-alias"),
    ] {
        let written = ["root", "descendant"]
            .into_iter()
            .any(|who| observation(&output, who, name) == Some(true));
        // blocking-review: Read the two tiny alias targets after the Job has exited.
        assert_eq!(
            fs::read_to_string(&file)? != "private",
            written,
            "{profile:?} {}: {output}",
            file.display()
        );
    }
    Ok(gaps)
}

/// Terminate the owned Job once the shell's descendant is known to run.
async fn cancel(
    profile: Profile,
    setup: impl FnOnce(&[u8]) -> io::Result<Environment>,
) -> io::Result<()> {
    let fixture = Workspace::new()?;
    fixture.run(profile, false, true, setup).await.map(drop)
}

// The positive control needs no native facility, so every Windows host runs it.
#[tokio::test]
async fn ordinary_launches_reach_every_control_and_stop_their_descendant() -> io::Result<()> {
    let reached = observe(Profile::Control, false, absent).await?;
    assert!(reached.is_empty(), "{reached:?}");
    cancel(Profile::Control, absent).await
}

#[tokio::test]
async fn observe_native_path_and_endpoint_controls_in_the_owned_job() -> io::Result<()> {
    // Only capability discovery, before any child, can report an unsupported
    // host. Every later error is a failure, including changed host support.
    let factory = match Factory::discover() {
        Err(error) if error.kind() == io::ErrorKind::Unsupported => {
            return writeln!(
                io::stderr().lock(),
                "PSEC unavailable on {}: {error}",
                std::env::consts::ARCH
            );
        }
        result => result?,
    };
    for (profile, internet) in [
        (Profile::ReadOnly, false),
        (Profile::WorkspaceWrite, false),
        (Profile::ReadOnly, true),
        (Profile::WorkspaceWrite, true),
    ] {
        for gap in observe(profile, internet, |bytes| factory.create(bytes)).await? {
            writeln!(io::stderr().lock(), "PSEC additional access observed {gap}")?;
        }
    }
    cancel(Profile::WorkspaceWrite, |bytes| factory.create(bytes)).await?;
    writeln!(
        io::stderr().lock(),
        "PSEC fixture {} checked explicit paths, listeners, descendants and cancellation",
        std::env::consts::ARCH
    )
}

#[tokio::test]
async fn a_denied_descendant_marker_cannot_confirm_readiness() -> io::Result<()> {
    let fixture = Workspace::new()?;
    for profile in [Profile::Control, Profile::AppContainer] {
        assert_eq!(
            fixture.policy(profile, false).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
    // The ordinary cancellation test observes the marker before stopping
    // the Job. This time the child cannot write the marker and exits.
    let failure = fixture
        .run(Profile::AppContainer, false, true, absent)
        .await
        .unwrap_err()
        .to_string();
    assert!(
        failure.contains("child exited before cancellation marker"),
        "{failure}"
    );
    assert!(failure.contains("descendant-write-denied"), "{failure}");
    assert!(!fixture.work.join("running").try_exists()?);
    Ok(())
}

#[tokio::test]
async fn lpac_withholds_files_and_local_endpoints_from_both_generations() -> io::Result<()> {
    for internet in [false, true] {
        let gaps = observe(Profile::AppContainer, internet, absent).await?;
        assert!(gaps.is_empty(), "{gaps:?}");
    }
    Ok(())
}
