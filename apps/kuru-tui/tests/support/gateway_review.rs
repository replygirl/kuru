//! Local audience reviews must bind exactly the displayed destination.
#[cfg(windows)]
use super::{EXIT, READY, SERIAL};
#[cfg(unix)]
use super::{EXIT_TIMEOUT as EXIT, READY_TIMEOUT as READY};
use super::{Sandbox, Terminal};
use anyhow::{Result, ensure};
use kuru_gateway::{
    Access, Address, Audience, Book, Channel, Conversation, Decision, Group, Installation,
    Workspace,
};
use kuru_memory::{MemoryStore, project::Project};
use kuru_platform::fs::Directory;
use std::{io::Write, sync::Arc};
use uuid::Uuid;

pub(super) fn start(env: &Sandbox, label: &str, args: &[&str]) -> Result<Terminal> {
    // This helper never registers a task on the developer's account.
    let scheduler = if label == "scheduler-unavailable" {
        "missing"
    } else {
        "record"
    };
    let width = if label == "accept" { 80 } else { 130 };
    let mut params = vec![
        "-C".to_owned(),
        env.project.to_string_lossy().into_owned(),
        "--data-dir".into(),
        env.data.to_string_lossy().into_owned(),
        "gateway".into(),
    ];
    params.extend(args.iter().map(|arg| arg.to_string()));
    #[cfg(windows)]
    let environment = {
        let mut values = env.environment.clone();
        values.insert("KURU_CHECKIN_SCHEDULER_FIXTURE".into(), scheduler.into());
        values
    };
    #[cfg(windows)]
    return Terminal::spawn(
        &env.root.join(label),
        serde_json::json!({
            "mode":"app","binary":env!("CARGO_BIN_EXE_kuru"),"args":params,"environment":environment,"cwd":env.project
        }),
        38,
        width,
    );
    #[cfg(unix)]
    {
        let _ = label;
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_kuru"));
        cmd.args(params)
            .env("KURU_CHECKIN_SCHEDULER_FIXTURE", scheduler)
            .env("XDG_CONFIG_HOME", env.root.path().join("config"))
            .env_remove("KURU_MANAGED_CONFIG")
            .env_remove("OPENAI_API_KEY")
            .env(
                kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                env.root.owner_diagnostic_path(),
            );
        Terminal::spawn(cmd, 38, width)
    }
}

pub(super) fn wait(terminal: &mut Terminal, words: &[&str]) -> Result<()> {
    #[cfg(windows)]
    return terminal.text(words, READY);
    #[cfg(unix)]
    terminal.wait_text_with_timeout(words, &[], READY)
}

pub(super) fn finish(terminal: &mut Terminal, success: bool) -> Result<()> {
    #[cfg(windows)]
    ensure!(
        terminal.finish(EXIT)?["status"]
            .as_i64()
            .is_some_and(|code| (code == 0) == success)
    );
    #[cfg(unix)]
    {
        if success {
            terminal.wait_exit(EXIT)?;
        } else {
            terminal.wait_exited(EXIT)?;
        }
        terminal.assert_restored()?;
    }
    Ok(())
}

fn seed(project: &Project, env: &Sandbox) -> Result<Book> {
    let area = Workspace {
        scope: project.scope(),
        root: project.workspace().to_owned(),
        identity: project.workspace_root().identity().to_bytes(),
    };
    let install = Installation {
        channel: Channel::Telegram,
        id: "17".into(),
    };
    let mut book = Book::empty();
    book.enable(Group {
        installation: install.clone(),
        room: "-447".into(),
        enabled_at: 1,
    })?;
    for sender in ["90", "91"] {
        let address = Address {
            installation: install.clone(),
            sender: sender.into(),
            conversation: Conversation {
                audience: Audience::Group,
                room: "-447".into(),
                thread: Some("12".into()),
            },
        };
        let Decision::Invite(code) = book.receive(&address, true, Uuid::new_v4(), 2, 2)? else {
            anyhow::bail!("invite expected")
        };
        book.pair(code, 3, area.clone(), Access::default())?;
        let Decision::Inform(info) = book.receive(&address, true, Uuid::new_v4(), 4, 4)? else {
            anyhow::bail!("notice expected")
        };
        book.acknowledge(&info)?;
    }
    let data = Directory::ensure_private(&env.data)?;
    let dir = data.create_private_directory("gateway".as_ref())?;
    dir.create_new("access.json".as_ref())?
        .write_all(&book.encode()?)?;
    dir.create_new("deliveries.json".as_ref())?
        .write_all(&kuru_gateway::DeliveryWindow::empty().encode()?)?;
    Ok(book)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_gateway_redirect_binds_a_session_only_after_local_audience_review() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let env = Sandbox::warmed().await?;
        let project = Project::from_cwd(&env.project).await?;
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), project.scope())
                .await?;
        let store = MemoryStore::open(options).await?;
        let mut harness = kuru_runtime::Harness::new(
            kuru_core::Config {
                provider: "demo".into(),
                model: "demo".into(),
                dream_on_exit: false,
                dream_every: 0,
                ..Default::default()
            },
            &env.project,
            store.clone(),
            Arc::new(kuru_connectors::DemoProvider),
            None,
        )
        .await?;
        let selected = harness.session.id.clone();
        harness.run("local private session content").await?;
        harness.shutdown(false).await?;
        drop(harness);
        store.close().await?;
        let book = seed(&project, &env)?;
        let path = env.data.join("gateway/access.json");
        for (label, n, sender) in [
            ("declined", 0, "90"),
            ("stale", 0, "90"),
            ("accepted", 1, "91"),
        ] {
            let id = book.bindings()[n].id.to_string();
            let mut review = start(&env, label, &["bind", &id, &selected])?;
            wait(
                &mut review,
                &[
                    "Gateway audience review",
                    &format!("Telegram installation 17, account {sender} (guest)"),
                    "group:-447:12",
                    "Project ",
                    &selected,
                    "Everyone in this group and the operator can read replies",
                    "Redirect this conversation? [y/N]",
                ],
            )?;
            ensure!(!review.screen().contains("local private session content"));
            if label == "stale" {
                let pairing = book.bindings()[0].pairing.to_string();
                let mut removal = start(&env, "remove", &["revoke", &pairing])?;
                wait(&mut removal, &["Revoked", &pairing])?;
                finish(&mut removal, true)?;
            }
            review.send(if label == "declined" { b"n\r" } else { b"y\r" })?;
            let outcome = match label {
                "declined" => "gateway session unchanged",
                "stale" => "gateway binding changed before selection",
                _ => "Redirected.",
            };
            wait(&mut review, &[outcome])?;
            finish(&mut review, label == "accepted")?;
            let after = Book::decode(&std::fs::read(&path)?)?;
            match label {
                "declined" => ensure!(after.encode()? == book.encode()?),
                "stale" => {
                    ensure!(after.bindings().len() == 1 && after.bindings()[0].session.is_none())
                }
                _ => ensure!(
                    after.bindings().len() == 1
                        && after.bindings()[0].session.as_deref() == Some(selected.as_str())
                        && after.bindings()[0].id != book.bindings()[1].id
                ),
            }
        }
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_caps_require_a_local_decision_and_are_kept_for_the_selected_user() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let env = Sandbox::warmed().await?;
        super::checkin_fixture::seed(&env.data, &env.project).await?;
        let args = ["checkins", "limits", "--per-channel", "2", "--total", "4"];
        for (label, reply, expected, success) in [
            ("unchanged", b"n\r", "check-in limits unchanged", false),
            ("changed", b"y\r", "2 per conversation, 4 total", true),
        ] {
            let mut terminal = start(&env, label, &args)?;
            wait(
                &mut terminal,
                &[
                    "default 1 per conversation, 3 total",
                    "Apply to every project for this local user? [y/N]",
                ],
            )?;
            ensure!(!terminal.screen().contains("FAKE_PRIVATE"));
            terminal.send(reply)?;
            wait(&mut terminal, &[expected])?;
            finish(&mut terminal, success)?;
            let after = super::checkin_fixture::policy(&env.data)?;
            ensure!(after.limits().total == if success { 4 } else { 3 });
            ensure!(after.plans().len() == 1);
        }
        Ok(())
    })
    .await
}

#[cfg(feature = "test-support")]
pub(super) fn consent(
    env: &Sandbox,
    label: &str,
    id: &str,
    minutes: &str,
    purpose: &str,
) -> Result<Terminal> {
    let mut terminal = start(
        env,
        label,
        &["checkins", "enable", id, "--minutes", minutes],
    )?;
    wait(
        &mut terminal,
        &[
            "Scheduled check-in · profile default",
            "installation 17 · account 90 (guest)",
            "Conversation dm:90",
            "Project",
            "Session",
            "1 per conversation, 3 total",
            "default 1 per conversation, 3 total",
            "only while a gateway is running",
            "pending Telegram stops",
            "same --data-dir",
            "Purpose (one line",
        ],
    )?;
    terminal.send(format!("{purpose}\r").as_bytes())?;
    wait(
        &mut terminal,
        &[
            "Allow unattended delivery to this conversation? [y/N]",
            purpose,
        ],
    )?;
    #[cfg(unix)]
    if let Some(dir) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
        std::fs::create_dir_all(&dir)?;
        std::fs::write(
            std::path::PathBuf::from(dir).join(format!("checkin-{label}.txt")),
            terminal.screen(),
        )?;
    }
    Ok(terminal)
}

#[cfg(feature = "test-support")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_enrollment_is_local_and_the_last_stop_removes_the_registration() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let env = Sandbox::warmed().await?;
        let id = super::checkin_fixture::seed(&env.data, &env.project)
            .await?
            .to_string();
        let file = env.data.join("gateway/scheduler.fixture");
        let read = || super::checkin_fixture::policy(&env.data);
        let mut terminal = start(&env, "stop-seed", &["checkins", "off", &id])?;
        finish(&mut terminal, true)?;
        ensure!(read()?.plans().is_empty());
        let purpose = "isolated-test-purpose";
        for (label, reply, result) in [
            ("decline", b"n\r", "check-in not enabled"),
            (
                "scheduler-unavailable",
                b"y\r",
                "per-user scheduler unavailable",
            ),
            ("accept", b"y\r", "Enabled check-ins"),
        ] {
            let mut t = consent(&env, label, &id, "35", purpose)?;
            t.send(reply)?;
            wait(&mut t, &[result])?;
            finish(&mut t, label == "accept")?;
            if label != "accept" {
                ensure!(read()?.plans().is_empty());
                continue;
            }
            let policy = read()?;
            ensure!(
                policy.plans().len() == 1
                    && policy.plans()[0].minutes == 35
                    && policy.plans()[0].purpose == purpose
            );
            let job = std::fs::read_to_string(&file)?;
            ensure!(!job.contains(purpose) && !job.contains(&id) && !job.contains("dm:90"));
            let record: serde_json::Value = serde_json::from_str(&job)?;
            ensure!(
                record["args"][0] == "--profile"
                    && record["args"][1] == "default"
                    && record["args"][2] == "--data-dir"
                    && record["args"][6] == "--scheduled"
            );
        }
        let mut terminal = start(&env, "stop-review", &["checkins", "off", "all"])?;
        finish(&mut terminal, true)?;
        ensure!(read()?.plans().is_empty() && std::fs::read(&file)? == b"null");
        Ok(())
    })
    .await
}
