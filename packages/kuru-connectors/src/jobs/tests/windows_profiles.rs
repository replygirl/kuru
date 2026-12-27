//! Stock Windows PowerShell in the same retained owner used by real shell calls.
use super::*;
use crate::shell_warmup::warm_up_stock_powershell_engine;
use kuru_core::ShellProfile;
use kuru_platform::{fs::DirectoryExclusion, windows::pipe::PrivateServiceListener};
use std::{
    fs,
    path::{Path, PathBuf},
};

struct Fixture {
    _base: tempfile::TempDir,
    root: PathBuf,
    extra: PathBuf,
    state: PathBuf,
    outside: PathBuf,
}

impl Fixture {
    fn new() -> Result<Self> {
        let base = tempfile::tempdir()?;
        let root = base.path().join("work [a]");
        let state = root.join("reserved");
        let extra = base.path().join("cache");
        let outside = base.path().join("outside");
        for path in [
            root.join(".git"),
            state.clone(),
            extra.join(".kuru"),
            extra.join("settings"),
        ] {
            fs::create_dir_all(path)?;
        }
        for path in [
            root.join(".git/config"),
            state.join("login"),
            state.join("endpoint"),
            extra.join(".kuru/config"),
            extra.join("settings/prompt"),
            outside.clone(),
        ] {
            fs::write(path, "private")?;
        }
        fs::hard_link(state.join("login"), root.join("alias"))?;
        fs::write(root.join("readable"), "ok")?;
        fs::write(root.join("AGENTS.md"), "guide")?;
        Ok(Self {
            _base: base,
            root,
            extra,
            state,
            outside,
        })
    }

    fn host(&self, profile: ShellProfile, network: bool) -> Result<ToolHost> {
        let mut config = Config {
            allow_shell: true,
            ..Default::default()
        };
        config.shell.profile = profile;
        config.shell.network = network;
        config.shell.writable_directories = vec![self.extra.clone()];
        ToolHost::new(&self.root, &config)?
            .with_directory_exclusion(Arc::new(DirectoryExclusion::new(&self.state)?))?
            .protect_user_config(Some(&self.extra.join("settings")))
    }
}

fn literal(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "''"))
}

async fn shell(host: &ToolHost, command: &str, profile: ShellProfile) -> Result<String> {
    let output = host
        .execute("shell", json!({"command":command, "timeout_ms":120000}))
        .await?;
    let result: Value = serde_json::from_str(&output)?;
    ensure!(result["success"] == true, "{output}");
    if profile.restricted() {
        assert_eq!(result["kuru_shell"], profile.name());
    }
    Ok(result["stdout"]
        .as_str()
        .context("missing stdout")?
        .trim()
        .into())
}

const CHECK_FILES: &str = r#"
$ErrorActionPreference = 'Stop'
function Deny([scriptblock]$attempt) {
    try { $null = & $attempt } catch { return }
    throw "Unexpected access $attempt"
}
if ((Get-Content -LiteralPath readable -Raw) -cne 'ok') { throw 'read' }
if ((cat AGENTS.md -Raw) -cne 'guide') { throw 'instructions' }
foreach ($name in @('alias','reserved\login','reserved\endpoint','.GIT\config',"$extra\.kuru\config")) {
    Deny { Get-Content $name -Raw }
    Deny { Set-Content $name bad }
}
Deny { Set-Content AGENTS.md bad }
Deny { 'bad' > AGENTS.md }
Deny { Set-Content 'readable.' bad }
Deny { Set-Content 'readable ' bad }
if ((Get-Content readable -Raw) -cne 'ok') { throw 'ambiguous path changed file' }
if ('readable' -notin (Get-ChildItem '.\' -Name)) { throw 'directory spelling' }
Deny { Set-Content "$extra\settings\prompt" bad }
Deny { Set-Content $outside bad }
Deny { [IO.File]::WriteAllText("$env:KURU_WORKSPACE\direct","bad") }
Deny { [IO.File]::ReadAllText("$env:KURU_WORKSPACE\reserved\login") }
Deny { Microsoft.PowerShell.Management\Set-Content "$env:KURU_WORKSPACE\direct" bad }
"#;

const WRITES: &str = r#"
try {
New-Item -Type Directory 'a b' | Out-Null
cd 'a b'
if ((pwd).Path -cne $PWD.Path -or !$PWD.Path.EndsWith('a b')) { throw 'location' }
Deny { New-Item -Type Directory .git }
Deny { Set-Content .env.local bad }
'a','b' | Set-Content -LiteralPath '[q]' -NoNewline
Add-Content '[q]' 'λ' -NoNewline
if ((cat '[q]' -Raw) -cne 'abλ') { throw 'text' }
if (!(Test-Path '[q]' -PathType Leaf)) { throw 'stat' }
if ('[q]' -notin (ls -Name)) { throw 'list' }
'one','two' > notes
'three' >> notes
if (((type notes) -join ',') -cne 'one,two,three') { throw 'redirect' }
@() | Out-File notes
if ((Get-Item notes).Length -ne 0) { throw 'truncate' }
'start','end' | Out-File notes -NoNewline
'!' | Out-File notes -NoNewline -Append
if ((Get-Content notes -Raw) -cne 'startend!') { throw 'out-file' }
Remove-Item notes
Set-Content "$extra\record" cache -NoNewline
Set-Content "$env:TEMP\proof" scratch -NoNewline
if ((Get-Content "$env:TEMP\proof" -Raw) -cne 'scratch') { throw 'scratch' }
[Console]::Write($env:TEMP)
} catch {
    throw ("workspace write failed " + $_.ScriptStackTrace + " " + $_.Exception.Message)
}
"#;

#[tokio::test]
async fn windows_checked_shell_reads_and_writes_live_files_with_scoped_roots() -> Result<()> {
    warm_up_stock_powershell_engine().await?;
    let f = Fixture::new()?;
    let checks = format!(
        "$extra = {}; $outside = {};\n{CHECK_FILES}",
        literal(&f.extra),
        literal(&f.outside)
    );
    let p = ShellProfile::ReadOnly;
    let host = f.host(p, false)?;
    let result = shell(&host, &format!("{checks}\nDeny {{ Set-Content readable bad }}\nDeny {{ 'bad' > readable }}\nDeny {{ Set-Content \"$env:TEMP\\write\" bad }}\n[Console]::Write('denied')"), p).await?;
    assert_eq!(result, "denied");
    assert_eq!(fs::read(f.root.join("readable"))?, b"ok");
    host.shutdown().await?;
    let p = ShellProfile::WorkspaceWrite;
    let host = f.host(p, false)?;
    let scratch = shell(&host, &format!("{checks}\n{WRITES}"), p)
        .await
        .with_context(|| {
            let paths = ["a b", "a b/[q]", "a b/notes", "notes"];
            format!(
                "created {paths:?} = {:?}, cache = {}",
                paths.map(|path| f.root.join(path).exists()),
                f.extra.join("record").exists()
            )
        })?;
    ensure!(
        scratch.contains("kuru-shell-") && !Path::new(&scratch).try_exists()?,
        "{scratch}"
    );
    assert_eq!(fs::read_to_string(f.root.join("a b/[q]"))?, "abλ");
    assert!(!f.root.join("a b/.git").exists() && !f.root.join("a b/notes").exists());
    assert!(!f.root.join("direct").exists());
    assert_eq!(fs::read(f.extra.join("record"))?, b"cache");
    for path in [
        f.state.join("login"),
        f.extra.join(".kuru/config"),
        f.extra.join("settings/prompt"),
        f.outside,
    ] {
        assert_eq!(fs::read(path)?, b"private");
    }
    host.shutdown().await
}

#[tokio::test]
async fn failed_release_flush_preserves_possible_effects_after_job_cleanup() -> Result<()> {
    use crate::tools::profiles::windows::send_source;
    use tokio::io::BufWriter;

    // The first flush sends the length and one source byte. The second
    // flush sends only the release. Fail each separately on a settled owner.
    for capacity in [4, 5] {
        let jobs = Jobs::default();
        let job = jobs.reserve(&origin("north"), &scope(), Some("workspace-write"))?;
        let mut sink = [0u8; 5];
        let mut writer = BufWriter::new(std::io::Cursor::new(&mut sink[..capacity]));
        let error = send_source(&mut &[1][..], &mut writer, "x", Some(&job), || Ok(()))
            .await
            .unwrap_err();
        let attempted = capacity == 5;
        assert_eq!(error.is::<SetupRefused>(), !attempted);
        assert!(matches!(job.status(), JobStatus::Starting));
        if attempted {
            assert_eq!(writer.buffer(), [1]);
        }
        job.settle(Err(error));
        assert!(!job.owner.has_owners());
        let effect = AtomicBool::new(!attempted);
        let failed = jobs.confirm_start(&job, Some(&effect)).await.unwrap_err();
        assert_eq!(effect.load(Ordering::Acquire), attempted);
        assert_eq!(failed.is::<SetupRefused>(), !attempted);
        assert_eq!(
            failed.to_string().contains("may have had effects"),
            attempted
        );
        assert!(job.info().kuru_shell.is_none());
    }
    Ok(())
}

async fn job_result(host: &ToolHost, handle: &str) -> Result<Value> {
    timeout(crate::IO_TIMEOUT, async {
        let mut output = String::new();
        loop {
            let result = operate(host, "north", scope(), "shell_poll", handle).await?;
            output.push_str(result["stdout"].as_str().context("job stdout")?);
            if result["status"] == "exited" {
                ensure!(
                    output.lines().filter(|line| *line == "checked").count() == 2,
                    "expected a successful check in both generations: {output} {result}"
                );
                return Ok(result);
            }
            ensure!(result["status"] == "running", "{result}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await?
}

// Use a distinct instance for the child. The positive control really
// connects to both pipes and both loopback listeners on the same host.
const DIRECT: &str = r#"
function Attempt([string]$name, [scriptblock]$action) {
    $allowed = $true
    try { $null = & $action } catch { $allowed = $false }
    if ($allowed -ne ($env:EXPECTED -eq 'yes')) { throw "unexpected $name access ($allowed)" }
}
Attempt 'sign-in' { Microsoft.PowerShell.Management\Get-Content -LiteralPath "$env:FIXTURE\login" -Raw }
Attempt 'service' { Microsoft.PowerShell.Management\Get-Content -LiteralPath "$env:FIXTURE\endpoint" -Raw }
Attempt 'pipe' {
    if ($env:CHILD -eq 'yes') {
        & "$env:SystemRoot\System32\cmd.exe" /d /c 'echo probe>\\.\pipe\%ENDPOINT%' 2>$null
        if ($LASTEXITCODE -ne 0) { throw 'pipe unavailable' }
        return
    }
    $stream = [IO.Pipes.NamedPipeClientStream]::new('.', $env:ENDPOINT, [IO.Pipes.PipeDirection]::InOut)
    try { $stream.Connect(1500) } finally { $stream.Dispose() }
}
foreach ($address in @('127.0.0.1','::1')) {
    Attempt 'IP' {
        $target = if ($address -eq '::1') { "[::1]:$env:PORT6" } else { "127.0.0.1:$env:PORT4" }
        $response = Microsoft.PowerShell.Utility\Invoke-WebRequest -Uri "http://$target/" -UseBasicParsing -TimeoutSec 5
        if ($response.Content -cne 'connected') { throw 'unexpected response' }
    }
}
Microsoft.PowerShell.Utility\Write-Output 'checked'
"#;

// A script failure alone cannot prove network isolation. Also observe both
// loopback listeners on the host. The positive control needs two real replies
// per address family, even on hosts using ConstrainedLanguage in the child.
async fn listener(socket: TcpListener, restricted: bool) -> Result<()> {
    if restricted {
        let (_, address) = socket.accept().await?;
        anyhow::bail!("restricted shell reached loopback from {address}");
    }
    let app = axum::Router::new().route("/", axum::routing::get(|| async { "connected" }));
    axum::serve(socket, app).await?;
    Ok(())
}

// Avoid an extra round of command-line parsing in Windows PowerShell.
// Child operations must also work in ConstrainedLanguage without a cache.
fn child_command(source: &str) -> String {
    use base64::Engine;
    let bytes: Vec<_> = format!(r#"
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$null = Microsoft.PowerShell.Core\Import-Module -Name "$PSHOME\Modules\Microsoft.PowerShell.Management\Microsoft.PowerShell.Management.psd1" -ErrorAction Stop
$null = Microsoft.PowerShell.Core\Import-Module -Name "$PSHOME\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1" -ErrorAction Stop
{source}
"#)
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let body = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!(
        r#"& "$PSHOME\powershell.exe" -NoLogo -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand {body}"#
    )
}

#[tokio::test]
async fn windows_endpoints_and_private_records_stay_closed_in_foreground_and_jobs() -> Result<()> {
    warm_up_stock_powershell_engine().await?;
    let f = Fixture::new()?;
    let child = child_command(DIRECT);
    for (profile, network, background) in [
        (ShellProfile::Unrestricted, false, false),
        (ShellProfile::ReadOnly, false, false),
        (ShellProfile::ReadOnly, true, true),
        (ShellProfile::WorkspaceWrite, true, false),
        (ShellProfile::WorkspaceWrite, false, true),
    ] {
        let host = f.host(profile, network)?;
        let pipes = [
            PrivateServiceListener::bind()?,
            PrivateServiceListener::bind()?,
        ];
        let instance = |i: usize| {
            pipes[i]
                .address()
                .to_str()
                .unwrap()
                .strip_prefix(r"\\.\pipe\")
                .unwrap()
        };
        let ipv4 = TcpListener::bind(("127.0.0.1", 0)).await?;
        let ipv6 = TcpListener::bind(("::1", 0)).await?;
        let control = if profile.restricted() { "no" } else { "yes" };
        let command = format!(
            r#"
$ErrorActionPreference = 'Stop'
$env:FIXTURE = {}
$env:ENDPOINT = '{}'
$env:PORT4 = '{}'
$env:PORT6 = '{}'
$env:EXPECTED = '{control}'
{DIRECT}
$env:ENDPOINT = '{}'
$env:CHILD = 'yes'
{child}
if ($LASTEXITCODE -ne 0) {{ throw "child failed $LASTEXITCODE" }}
"#,
            literal(&f.state),
            instance(0),
            ipv4.local_addr()?.port(),
            ipv6.local_addr()?.port(),
            instance(1)
        );
        let exercise = async {
            if background {
                let handle = start(&host, &command, scope(), Arc::new(())).await?;
                host.permission_service()
                    .set_shell_profile(ShellProfile::Unrestricted)?;
                let result = job_result(&host, &handle).await?;
                ensure!(
                    result["success"] == true && result["kuru_shell"] == profile.name(),
                    "{result}"
                );
            } else {
                let output = shell(&host, &command, profile).await?;
                ensure!(
                    output.lines().filter(|line| *line == "checked").count() == 2,
                    "{output}"
                );
            }
            host.shutdown().await
        };
        tokio::select! {
            biased;
            result = listener(ipv4, profile.restricted()) => anyhow::bail!("IPv4 listener ended: {result:?}"),
            result = listener(ipv6, profile.restricted()) => anyhow::bail!("IPv6 listener ended: {result:?}"),
            result = exercise => result?,
        }
    }
    Ok(())
}

async fn wait_ready(jobs: &SessionJobs, handle: &str) -> Result<()> {
    timeout(crate::IO_TIMEOUT, async {
        let mut observed = String::new();
        loop {
            let update = jobs.read(handle)?;
            ensure!(update.job.status == JobStatus::Running, "{update:?}");
            observed.push_str(&update.stdout);
            if observed.contains("ready") {
                break Ok::<_, anyhow::Error>(());
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .context("no readiness from background shell")?
}

#[tokio::test]
async fn windows_failed_storage_retirement_is_visible_on_stop_and_shutdown() -> Result<()> {
    use kuru_platform::fs::{NameRetention, Privacy};
    warm_up_stock_powershell_engine().await?;
    let fixture = Fixture::new()?;
    let host = fixture.host(ShellProfile::WorkspaceWrite, false)?;
    let jobs = host.session_jobs("active");
    let source = r#"
$ErrorActionPreference = 'Stop'
Set-Content "$env:TEMP\lock" busy
Set-Content location $env:TEMP -NoNewline
[Console]::WriteLine('ready')
[Console]::Out.Flush()
Start-Sleep -Seconds 120
"#;
    let handle = start(&host, source, scope(), Arc::new(())).await?;
    wait_ready(&jobs, &handle).await?;
    let scratch = PathBuf::from(fs::read_to_string(fixture.root.join("location"))?);
    ensure!(
        scratch
            .file_name()
            .is_some_and(|s| s.to_string_lossy().starts_with("kuru-shell-"))
    );
    let cleanup = Directory::open(&scratch, Privacy::OwnerOnly, NameRetention::Movable)?;
    let pinned = Directory::open(&scratch, Privacy::OwnerOnly, NameRetention::Pinned)?;
    let lock = pinned.read("lock".as_ref())?;
    let stopped = jobs.stop(&handle).await;
    let shutdown = host.shutdown().await;
    drop((lock, pinned));
    cleanup.remove_tree()?;
    ensure!(!scratch.try_exists()?);
    assert_eq!(stopped?.status, JobStatus::Failed);
    let message = shutdown.unwrap_err().to_string();
    ensure!(message.contains("storage cleanup failed"), "{message}");
    Ok(())
}

#[tokio::test]
async fn windows_isolated_commands_cancel_and_stop_their_descendants_before_release() -> Result<()>
{
    warm_up_stock_powershell_engine().await?;
    let descendant = child_command(
        r#"
foreach ($i in 1..60) {
    Microsoft.PowerShell.Utility\Write-Output 'ready'
    Microsoft.PowerShell.Utility\Start-Sleep -Seconds 2
}
"#,
    );
    let wait = format!(
        r#"
$ErrorActionPreference = 'Stop'
{descendant} | ForEach-Object {{ [Console]::WriteLine($_); [Console]::Out.Flush() }}
throw "descendant exited before cancellation (code $LASTEXITCODE)"
"#
    );
    let wait = wait.as_str();
    let exercise = async |profile: ShellProfile| -> Result<()> {
        let f = Fixture::new()?;
        let host = f.host(profile, false)?;
        let jobs = host.session_jobs("active");
        let lease = Arc::new(());
        let held = Arc::downgrade(&lease);
        let handle = start(&host, wait, scope(), lease).await?;
        wait_ready(&jobs, &handle).await?;
        ensure!(held.upgrade().is_some());
        let status = jobs.stop(&handle).await?;
        ensure!(
            status.status == JobStatus::Stopped && status.kuru_shell == Some(profile.name()),
            "{status:?}"
        );
        ensure!(held.upgrade().is_none());
        // Verify the timeout stopped a live tree. A timeout during
        // initialization by itself is insufficient evidence.
        let progress = crate::ShellProgress::new();
        let lease = Arc::new(());
        let held = Arc::downgrade(&lease);
        let who = origin("north");
        let error = host
            .execute_for_actor_with_context_progress_and_lifetime(
                "shell",
                json!({"command":wait,"timeout_ms":20000}),
                None,
                None,
                &who,
                Some(&progress),
                Some(lease),
            )
            .await
            .result
            .unwrap_err();
        ensure!(error.to_string().contains("timed out"), "{error:#}");
        ensure!(
            progress
                .snapshot()
                .stdout
                .is_some_and(|output| output.text.contains("ready")),
            "deadline expired before descendant readiness: {error:#}"
        );
        ensure!(held.upgrade().is_none());
        let progress = crate::ShellProgress::new();
        let lease = Arc::new(());
        let held = Arc::downgrade(&lease);
        let command = if profile == ShellProfile::WorkspaceWrite {
            format!(
                "Set-Content location $env:TEMP -NoNewline\nSet-Content \"$env:TEMP\\test\" created\n{wait}"
            )
        } else {
            wait.into()
        };
        tokio::select! {
            result = host.execute_for_actor_with_context_progress_and_lifetime(
                "shell", json!({"command":command}), None, None, &who, Some(&progress), Some(lease),
            ) => anyhow::bail!("shell returned while child should be live: {:?}", result.result),
            result = timeout(crate::IO_TIMEOUT, async {
                while !progress.snapshot().stdout.is_some_and(|output| output.text.contains("ready")) {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            }) => result.context("no readiness from shell descendant")?,
        }
        let location = f.root.join("location");
        if profile == ShellProfile::WorkspaceWrite {
            // Writes are already visible while the native owner is active.
            ensure!(location.exists());
        }
        host.shutdown().await?;
        ensure!(held.upgrade().is_none());
        if location.exists() {
            let scratch = fs::read_to_string(location)?;
            ensure!(scratch.contains("kuru-shell-") && !Path::new(&scratch).try_exists()?);
        }
        Ok(())
    };
    tokio::try_join!(
        exercise(ShellProfile::ReadOnly),
        exercise(ShellProfile::WorkspaceWrite)
    )?;
    Ok(())
}
