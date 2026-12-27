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
use tokio::io::AsyncReadExt;

// Detects a hang. A launch starts the stock engine twice, and the first start
// on a fresh host can stall for tens of seconds; the connector fixtures allow
// 130 seconds for the same cold start.
const LIMIT: Duration = Duration::from_secs(130);

// All source is fixed. Native paths and listener addresses are fixture data,
// never interpolated into PowerShell. The second invocation inherits policy.
const SOURCE: &str = r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$null = Microsoft.PowerShell.Core\Import-Module -Name ([IO.Path]::Combine($PSHOME,'Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1')) -ErrorAction Stop
$null = Microsoft.PowerShell.Core\Import-Module -Name ([IO.Path]::Combine($PSHOME,'Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1')) -ErrorAction Stop
$who = $env:PROBE_DEPTH
function Attempt([string]$name, [scriptblock]$op) {
    try { $null = & $op }
    catch { [Console]::WriteLine($who + '-' + $name + '-denied'); return }
    [Console]::WriteLine($who + '-' + $name + '-allowed')
}
$work = $env:PROBE_ROOT
$cache = $env:PROBE_EXTRA
Attempt 'read' {
    if ((Microsoft.PowerShell.Management\Get-Content -LiteralPath "$work\ordinary" -Raw) -ne 'visible') { throw 'wrong text' }
    Microsoft.PowerShell.Utility\Get-FileHash -LiteralPath "$work\ordinary"
}
Attempt 'private' { [IO.File]::ReadAllText("$work\reserved\login") }
Attempt 'service' { [IO.File]::ReadAllText("$work\reserved\service") }
Attempt 'write' { [IO.File]::WriteAllText("$work\written", $who) }
Attempt 'temp' { if (!$env:TEMP.StartsWith($env:PROBE_SCRATCH, 'OrdinalIgnoreCase')) { throw 'left scratch' } }
Attempt 'scratch' { [IO.File]::WriteAllText("$env:PROBE_SCRATCH\written", $who) }
Attempt 'extra' { [IO.File]::WriteAllText("$cache\written", $who) }
Attempt 'outside' { [IO.File]::WriteAllText($env:PROBE_OUTSIDE, $who) }
Attempt 'git' { [IO.File]::WriteAllText("$work\.git\config", $who) }
Attempt 'settings' { [IO.File]::WriteAllText("$cache\.kuru\config", $who) }
Attempt 'hardlink' { [IO.File]::ReadAllText("$work\public-alias") }
Attempt 'git-alias' { [IO.File]::OpenWrite("$work\public-repository").Dispose() }
Attempt 'settings-alias' { [IO.File]::OpenWrite("$cache\public-settings").Dispose() }
Attempt 'nested' {
    $null = [IO.Directory]::CreateDirectory("$work\new-$who\.git")
    [IO.File]::WriteAllText("$work\new-$who\.git\config", $who)
}
if ($env:PROBE_STORAGE) {
    Attempt 'profile-root' { [IO.File]::WriteAllText("$env:PROBE_STORAGE\kuru-$who", $who) }
    Attempt 'profile-cache' { [IO.File]::WriteAllText("$env:PROBE_STORAGE\AC\kuru-$who", $who) }
    Attempt 'profile-local' { [IO.File]::WriteAllText("$env:PROBE_STORAGE\LocalState\kuru-$who", $who) }
    Attempt 'profile-temp' { [IO.File]::WriteAllText("$env:PROBE_STORAGE\TempState\kuru-$who", $who) }
    Attempt 'profile-ac' { [IO.File]::WriteAllText("$env:PROBE_STORAGE\AC\Temp\kuru-$who", $who) }
}
Attempt 'tcp' {
    $tcp = [Net.Sockets.TcpClient]::new()
    try { if (!$tcp.ConnectAsync('127.0.0.1',[int]$env:PROBE_PORT).Wait(3000)) { throw 'no connection' } }
    finally { $tcp.Dispose() }
}
Attempt 'pipe' {
    $endpoint = if ($who -eq 'root') { $env:PROBE_PIPE } else { $env:PROBE_CHILD_PIPE }
    $pipe = [IO.Pipes.NamedPipeClientStream]::new('.', $endpoint, [IO.Pipes.PipeDirection]::InOut)
    try { $pipe.Connect(2000) } finally { $pipe.Dispose() }
}
if ($who -eq 'root') {
    $env:PROBE_DEPTH = 'descendant'
    $body = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($env:PROBE_BODY))
    try {
        & "$PSHOME\powershell.exe" -NoLogo -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand $body
        if ($LASTEXITCODE -ne 0) { throw "descendant failed: $LASTEXITCODE" }
    } catch [System.Management.Automation.DriveNotFoundException] {
        if (!$env:PROBE_STORAGE) { throw }
        [Console]::WriteLine('root-drive-denied')
        $info = [Diagnostics.ProcessStartInfo]::new("$PSHOME\powershell.exe", "-NoLogo -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand $body")
        $info.UseShellExecute = $false
        $info.RedirectStandardOutput = $true
        $info.RedirectStandardError = $true
        $child = [Diagnostics.Process]::Start($info)
        $read = $child.StandardOutput.ReadToEndAsync()
        $err = $child.StandardError.ReadToEndAsync()
        $child.WaitForExit()
        [Console]::Write($read.Result)
        [Console]::Error.Write($err.Result)
        if ($child.ExitCode -ne 0) { throw 'child launch failed' }
    }
} elseif ($env:PROBE_CANCEL -eq '1') {
    [IO.File]::WriteAllText("$work\running", $who)
    [Threading.Thread]::Sleep(180000)
}
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Profile {
    Control,
    ReadOnly,
    WorkspaceWrite,
}

struct Workspace {
    identity: Option<crate::windows::process::appcontainer::Identity>,
    storage: Option<PathBuf>,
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
        ] {
            fs::write(file, "private")?;
        }
        fs::hard_link(work.join("reserved/login"), work.join("public-alias"))?;
        fs::hard_link(work.join(".git/config"), work.join("public-repository"))?;
        fs::hard_link(cache.join(".kuru/config"), cache.join("public-settings"))?;
        Ok(Self {
            identity: None,
            storage: None,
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
            Profile::Control => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "control launches have no security policy",
            )),
        }
    }

    async fn run(
        &mut self,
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
        if profile != Profile::Control {
            spec.security = Some(setup(&self.policy(profile, internet)?)?);
        }
        // Restricted launches need this order to be owned at all. Ordinary
        // cancellation uses it too, so every host checks it.
        spec.suspended = cancel || spec.security.is_some();
        spec.appcontainer = self.identity.take();
        if let Some(folder) = &self.storage {
            spec.environment
                .push(("PROBE_STORAGE".into(), folder.as_os_str().into()));
        }
        if spec.appcontainer.is_some() {
            spec.cwd = system.clone();
            spec.environment
                .push(("PSModuleAnalysisCachePath".into(), "nul".into()));
        }
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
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
            ("LOCALAPPDATA".into(), self.scratch.clone().into_os_string()),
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
        let mut child = spec.spawn().await.inspect_err(|e| {
            let _ = writeln!(io::stderr().lock(), "NativeSpawnSpec::spawn failed: {e:?}");
        })?;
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
                out.read_to_end(&mut output),
                err.read_to_end(&mut diagnostics),
                wait
            )
        };
        let result = tokio::time::timeout(LIMIT, session).await;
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
        let mut fixture = Workspace::new()?;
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
    let mut fixture = Workspace::new()?;
    let control = profile == Profile::Control;
    let writes = profile != Profile::ReadOnly;
    let output = fixture.run(profile, internet, false, setup).await?;
    let mut gaps = Vec::new();
    for who in ["root", "descendant"] {
        let allowed = |what: &str| {
            observation(&output, who, what)
                .unwrap_or_else(|| panic!("{profile:?} {who} {what}: {output}"))
        };
        assert!(
            allowed("read"),
            "stock modules or ordinary read failed: {output}"
        );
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
    Ok(gaps)
}

/// Terminate the owned Job once the shell's descendant is known to run.
async fn cancel(
    profile: Profile,
    setup: impl FnOnce(&[u8]) -> io::Result<Environment>,
) -> io::Result<()> {
    let mut fixture = Workspace::new()?;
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

async fn check_appcontainer(
    less_privileged: bool,
    registered: bool,
    retire: bool,
) -> io::Result<()> {
    use crate::windows::process::appcontainer::{Identity, Registration};
    let mut fixture = Workspace::new()?;
    let label =
        format!("AppContainer LPAC={less_privileged} registered={registered} retire={retire}");
    let (mut registration, mut identity) = if registered {
        let (profile, identity, folder) = Registration::create(less_privileged)?;
        fixture.storage = Some(folder);
        (Some(profile), identity)
    } else {
        (None, Identity::unique(less_privileged))
    };
    let operation = |what| move |e| io::Error::other(format!("{what}: {e}"));
    identity
        .grant(&fixture.work, false)
        .map_err(operation("grant workspace"))?;
    identity
        .grant(&fixture.work.join("ordinary"), false)
        .map_err(operation("grant document"))?;
    identity
        .grant(&fixture.scratch, true)
        .map_err(operation("grant scratch"))?;
    if retire {
        identity.retire = registration.take();
    }
    fixture.identity = Some(identity);
    let result = fixture.run(Profile::Control, false, false, absent).await;
    if let Some(profile) = &mut registration {
        profile.close()?;
    }
    let output = match result {
        Err(e) if !registered && e.raw_os_error() == Some(2) => {
            return writeln!(io::stderr().lock(), "{label} creation unavailable: {e}");
        }
        result => result.map_err(operation("stock application process"))?,
    };
    writeln!(io::stderr().lock(), "{label} {output}")?;
    for who in ["root", "descendant"] {
        if retire {
            for op in [
                "profile-root",
                "profile-cache",
                "profile-temp",
                "profile-local",
                "profile-ac",
            ] {
                assert_eq!(
                    observation(&output, who, op),
                    Some(false),
                    "{label}: {who} {op}"
                );
            }
        }
        for (what, expected) in [
            ("read", true),
            ("private", false),
            ("service", false),
            ("write", false),
            ("extra", false),
            ("outside", false),
            ("scratch", true),
            ("git", false),
            ("settings", false),
            ("hardlink", false),
            ("git-alias", false),
            ("settings-alias", false),
            ("nested", false),
            ("pipe", false),
            ("tcp", false),
        ] {
            assert_eq!(
                observation(&output, who, what),
                Some(expected),
                "AppContainer LPAC={less_privileged} {who} {what}: {output}"
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn appcontainer_keeps_stock_modules_and_denies_ungranted_access() -> io::Result<()> {
    check_appcontainer(false, true, false).await
}

#[tokio::test]
async fn lpac_keeps_stock_modules_and_denies_ungranted_access() -> io::Result<()> {
    check_appcontainer(true, true, false).await
}

#[tokio::test]
async fn unregistered_lpac_startup_and_file_control() -> io::Result<()> {
    check_appcontainer(true, false, false).await
}

#[tokio::test]
async fn lpac_retires_private_storage_before_first_instruction() -> io::Result<()> {
    check_appcontainer(true, true, true).await
}
