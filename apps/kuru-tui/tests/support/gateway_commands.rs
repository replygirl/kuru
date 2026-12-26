//! Installed commands with real pipes and an isolated data directory.
use super::Sandbox;
use anyhow::{Context, Result, ensure};
use kuru_gateway::{Address, Audience, Book, Channel, Conversation, Decision, Installation};
use kuru_platform::fs::Directory;
use std::{
    fs,
    io::Write,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub(super) async fn invoke(
    env: &Sandbox,
    args: &[&str],
    input: &[u8],
    success: bool,
) -> Result<String> {
    let params = [&["gateway"][..], args].concat();
    #[cfg(unix)]
    let output = {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_kuru"));
        command
            .arg("-C")
            .arg(&env.project)
            .arg("--data-dir")
            .arg(&env.data)
            .args(&params)
            .env("XDG_CONFIG_HOME", env.root.path().join("config"))
            .env_remove("KURU_MANAGED_CONFIG")
            .env_remove("OPENAI_API_KEY")
            .env(
                kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                env.root.owner_diagnostic_path(),
            );
        super::headless_piped_output(
            command,
            input.to_vec(),
            env.startup_timeout + super::EXIT_TIMEOUT,
        )
        .await?
    };
    #[cfg(windows)]
    let output = super::headless::local_command(env, &params, input).await?;
    let out = String::from_utf8([output.stdout, output.stderr].concat())?;
    ensure!(!out.contains("FAKE_PRIVATE"), "credential reached output");
    ensure!(
        output.status.success() == success,
        "unexpected gateway command outcome: {out}"
    );
    Ok(out)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_administration_ignores_project_configuration_and_keeps_secrets_out_of_state()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(unix)]
        let env = Sandbox::warmed().await?;
        #[cfg(windows)]
        let env = Sandbox::warmed().await;
        let repo = env.project.join(".kuru");
        fs::create_dir_all(&repo)?;
        fs::write(repo.join("config.toml"), "[broken")?;
        let setup = invoke(
            &env,
            &["add", "telegram"],
            b"17:FAKE_PRIVATE\nextra\n",
            false,
        )
        .await?;
        ensure!(setup.contains("invalid Telegram credentials"));
        let initial = invoke(&env, &["list"], b"", true).await?;
        ensure!(initial.contains("No pending invitations"));
        let path = env.data.join("gateway");
        for entry in fs::read_dir(&path)? {
            let bytes = fs::read(entry?.path())?;
            ensure!(!String::from_utf8_lossy(&bytes).contains("FAKE_PRIVATE"));
        }
        ensure!(!path.join("installation").exists());
        ensure!(!path.join("access.json").exists());
        let empty = invoke(
            &env,
            &["bind", &Uuid::new_v4().to_string(), "ignored"],
            b"",
            false,
        )
        .await?;
        ensure!(empty.contains("requires a local terminal"));
        let empty = invoke(&env, &["list", "--allow-shell"], b"", false).await?;
        ensure!(empty.contains("--profile, -C and --data-dir"));
        let rejected = invoke(
            &env,
            &[
                "run",
                "--token-stdin",
                "telegram",
                "--shell-profile",
                "unrestricted",
            ],
            b"",
            false,
        )
        .await?;
        ensure!(rejected.contains("--profile, -C and --data-dir"));
        let current = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let install = Installation {
            channel: Channel::Telegram,
            id: "17".into(),
        };
        let direct = |sender: &str| Address {
            installation: install.clone(),
            sender: sender.into(),
            conversation: Conversation {
                audience: Audience::Direct,
                room: sender.into(),
                thread: None,
            },
        };
        let mut book = Book::empty();
        let mut invite = |sender: &str, time: u64| -> Result<String> {
            let Decision::Invite(code) =
                book.receive(&direct(sender), true, Uuid::new_v4(), time, time)?
            else {
                anyhow::bail!("missing code")
            };
            Ok(code.to_string())
        };
        let expired = invite("77", current - 3600)?;
        let code = invite("90", current)?;
        let guest = invite("91", current)?;
        let dir = Directory::ensure_private(&path)?;
        dir.create_new("access.json".as_ref())?
            .write_all(&book.encode()?)?;
        dir.create_new("deliveries.json".as_ref())?
            .write_all(&kuru_gateway::DeliveryWindow::empty().encode()?)?;
        let load = || -> Result<Book> { Book::decode(&fs::read(path.join("access.json"))?) };
        let pending = invoke(&env, &["list"], b"", true).await?;
        ensure!(pending.contains(&code) && pending.contains(&guest) && !pending.contains(&expired));
        let issue = invoke(&env, &["pair", &expired], b"", false).await?;
        ensure!(issue.contains("expired or unavailable"));
        invoke(&env, &["pair", &code, "--own", "--approve"], b"", true).await?;
        invoke(&env, &["pair", &code], b"", false).await?;
        let receipts = path.join("deliveries.json");
        let initial = fs::read(&receipts)?;
        kuru_gateway::DeliveryWindow::decode(&initial)?;
        fs::remove_file(&receipts)?;
        let diagnosis = invoke(&env, &["list"], b"", true).await?;
        ensure!(diagnosis.contains("Dispatch is blocked"));
        invoke(&env, &["pair", &guest], b"", false).await?;
        ensure!(load()?.pairings().len() == 1 && !receipts.exists());
        dir.create_new("deliveries.json".as_ref())?
            .write_all(&initial)?;
        invoke(&env, &["pair", &guest], b"", true).await?;
        let allowed = load()?;
        let own = allowed.pairings().first().context("own")?;
        let other = allowed.pairings().get(1).context("guest")?;
        ensure!(own.own && own.approval_room.as_deref() == Some("90"));
        ensure!(!other.own && other.approval_room.is_none());
        let project = kuru_memory::project::Project::from_cwd(&env.project).await?;
        ensure!(own.workspace.root == project.workspace() && own.workspace == other.workspace);
        let enable = ["group", "enable", "telegram", "17", "-749"];
        invoke(&env, &enable, b"", true).await?;
        let entries = invoke(&env, &["list"], b"", true).await?;
        for needle in [
            "own",
            "guest",
            "approver in dm:90",
            "room -749",
            &own.id.to_string(),
        ] {
            ensure!(entries.contains(needle));
        }
        ensure!(!entries.contains(&code) && !entries.contains(&guest));
        invoke(
            &env,
            &["group", "disable", "telegram", "17", "-749"],
            b"",
            true,
        )
        .await?;
        ensure!(load()?.groups().is_empty());
        // A moved checkout must never prevent local revocation.
        drop(project);
        fs::rename(&env.project, env.project.with_file_name("old checkout"))?;
        fs::create_dir(&env.project)?;
        fs::write(&receipts, b"{damaged")?;
        invoke(&env, &["revoke", &own.id.to_string()], b"", true).await?;
        ensure!(fs::read(&receipts)? == b"{damaged");
        let remaining = load()?;
        ensure!(remaining.pairings().len() == 1 && remaining.pairings()[0].id == other.id);
        ensure!(!path.join("installation").exists());
        Ok(())
    })
    .await
}
