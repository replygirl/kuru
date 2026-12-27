//! Synthetic channels share the same live driver as ordinary deliveries.
use super::*;
use crate::checkin_fixture;
use kuru_gateway::checkins::{Attempt, Block, Outcome, Suppression};

async fn setup(reply: Reply) -> Result<(Fixture, Bot, String)> {
    let f = fixture_at("ask", reply, "effect.txt").await?;
    let env = &f.sandbox;
    let selected = seed(env).await?;
    checkin_fixture::seed_with_session(
        &env.data,
        &env.project,
        Some(uuid::Uuid::parse_str(&selected)?),
    )
    .await?;
    register(env)?;
    let bot = Bot::start().await?;
    bot.state.lock().unwrap().immediate_idle = true;
    Ok((f, bot, selected))
}

pub(super) fn register(env: &Sandbox) -> Result<()> {
    let gateway = kuru_platform::fs::Directory::ensure_private(&env.data.join("gateway"))?;
    use std::io::Write;
    gateway.create_new("wakeup.json".as_ref())?.write_all(&serde_json::to_vec(&serde_json::json!({
        "key":uuid::Uuid::new_v4(),"config":env.root.path().join("config/kuru"),"profile":"default",
        "managed":null,"pending":null,"fixture":true
    }))?)?;
    Ok(())
}

async fn receipt(env: &Sandbox) -> Result<Attempt> {
    let path = env.data.join("gateway/checkin-00000000000000000001.json");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(120);
    loop {
        if path.exists() {
            return Attempt::decode(&fs::read(path)?);
        }
        ensure!(
            tokio::time::Instant::now() < deadline,
            "no scheduled receipt"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_unconfirmed_delivery_is_charged_only_once_on_restart() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (f, bot, selected) = setup(Reply::Guidance).await?;
        let env = &f.sandbox;
        bot.state.lock().unwrap().lose_reply = true;
        during(env, &bot, async {
            let row = receipt(env).await?;
            ensure!(
                row.outcome == Outcome::Uncertain && row.late && row.charged_at.is_some(),
                "unexpected receipt {:?}",
                row.outcome
            );
            ensure!(row.destination.session == selected && row.destination.address.sender == "90");
            ensure!(bot.sent(0, 90).await? == "PUBLIC_HTTP_ANSWER");
            wake(env, &bot, &scheduled_key(env)?).await?;
            ensure!(bot.state.lock().unwrap().identities == 1);
            ensure!(bot.count() == 1);
            Ok(())
        })
        .await?;
        let prior = contacts(&f);
        ensure!(
            prior.1 > 0
                && f.provider
                    .requests
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|request| request.to_string().contains("FAKE_PRIVATE purpose"))
        );
        let fresh = Bot::start().await?;
        fresh.state.lock().unwrap().immediate_idle = true;
        during(env, &fresh, async {
            fresh.wait(|s| s.polls.len() >= 2).await?;
            Ok(())
        })
        .await?;
        ensure!(
            fresh.count() == 0
                && contacts(&f) == prior
                && checkin_fixture::policy(&env.data)?.last_number() == 1
        );
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_off_during_generation_stops_the_prepared_reply() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (f, bot, _) = setup(Reply::Guidance).await?;
        let env = &f.sandbox;
        f.provider.pause_answer.store(true, Ordering::SeqCst);
        during(env, &bot, async {
            tokio::time::timeout(Duration::from_secs(120), f.provider.dispatched.notified())
                .await?;
            wake(env, &bot, &scheduled_key(env)?).await?;
            ensure!(bot.state.lock().unwrap().identities == 1);
            invoke(env, &["checkins", "off", "all"], b"", true).await?;
            f.provider.release.notify_one();
            let row = receipt(env).await?;
            ensure!(
                row.outcome == Outcome::Suppressed(Suppression::Off) && row.charged_at.is_none(),
                "unexpected outcome {:?}",
                row.outcome
            );
            ensure!(bot.count() == 0);
            Ok(())
        })
        .await
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_deny_and_unattended_ask_never_reach_the_room() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for deny in [true, false] {
            let (f, bot, _) = setup(Reply::Answer).await?;
            let env = &f.sandbox;
            if deny {
                let config = env.root.path().join("config/kuru/config.toml");
                let current = fs::read_to_string(&config)?;
                fs::write(
                    config,
                    format!(
                        "{current}\n[[permissions]]\naction='deny'\nselector={{kind='checkin'}}\n"
                    ),
                )?;
            }
            during(env, &bot, async {
                let row = receipt(env).await?;
                ensure!(
                    row.outcome == Outcome::Blocked(Block::Permission),
                    "unexpected outcome {:?}",
                    row.outcome
                );
                ensure!(
                    row.charged_at.is_none()
                        && bot.count() == 0
                        && !env.project.join("effect.txt").exists()
                );
                ensure!((contacts(&f).1 == 0) == deny);
                Ok(())
            })
            .await?;
        }
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_live_gateway_handles_a_held_off_before_first_dispatch() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (f, bot, _) = setup(Reply::Guidance).await?;
        let env = &f.sandbox;
        bot.push(message(1, 90, 90, "off"));
        during(env, &bot, async {
            let stopped = bot.sent(0, 90).await?;
            ensure!(stopped.contains("Check-ins are off in this conversation"));
            bot.wait(|s| s.polls.len() >= 3).await?;
            ensure!(
                checkin_fixture::policy(&env.data)?.plans().is_empty() && contacts(&f) == (0, 0)
            );
            Ok(())
        })
        .await
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_does_not_activate_an_unreviewed_project() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (f, bot, _) = setup(Reply::Guidance).await?;
        let env = &f.sandbox;
        fs::create_dir_all(env.project.join(".kuru"))?;
        fs::write(
            env.project.join(".kuru/config.toml"),
            "allow_shell = true\n",
        )?;
        during(env, &bot, async {
            let row = receipt(env).await?;
            ensure!(
                row.outcome == Outcome::Blocked(Block::Workspace),
                "unexpected outcome {:?}",
                row.outcome
            );
            ensure!(contacts(&f) == (0, 0) && bot.count() == 0);
            Ok(())
        })
        .await
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_reuses_the_live_terminal_and_preserves_the_composer() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use crate::{EXIT_TIMEOUT, READY_TIMEOUT, Terminal};
        let (f, bot, selected) = setup(Reply::Guidance).await?;
        let env = &f.sandbox;
        let mut cmd = env.command("responses");
        cmd.args(["--resume", &selected])
            .env("KURU_FIXTURE_KEY", "fixture")
            .env("NO_PROXY", "*")
            .env_remove("OPENAI_API_KEY")
            .env_remove("KURU_MANAGED_CONFIG");
        let mut tty = Terminal::spawn(cmd, 32, 100)?;
        tty.wait_idle()?;
        tty.send(b"LOCAL_DRAFT")?;
        tty.wait_composer_frame(&["LOCAL_DRAFT"], READY_TIMEOUT)?;
        during(env, &bot, async {
            let row = receipt(env).await?;
            ensure!(
                row.outcome == Outcome::Delivered && row.destination.session == selected,
                "unexpected outcome {:?}",
                row.outcome
            );
            ensure!(bot.sent(0, 90).await? == "PUBLIC_HTTP_ANSWER");
            ensure!(bot.state.lock().unwrap().identities == 1);
            tty.wait_composer_frame(
                &[
                    "check-in via telegram",
                    "dm:90",
                    "FAKE_PRIVATE purpose",
                    "LOCAL_DRAFT",
                    "PUBLIC_HTTP_ANSWER",
                    "2 turns",
                ],
                READY_TIMEOUT,
            )?;
            ensure!(!tty.screen().contains("PRIVATE_COGNITIVE_SENTINEL"));
            Ok(())
        })
        .await?;
        tty.send(&[0x7f; "LOCAL_DRAFT".len()])?;
        tty.wait_composer_frame(
            &["What shall we explore or build?", "↵ send"],
            READY_TIMEOUT,
        )?;
        tty.submit("/quit")?;
        tty.wait_exit(EXIT_TIMEOUT)?;
        tty.assert_restored()
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_never_sends_the_first_piece_of_an_oversized_answer() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (f, bot, _) = setup(Reply::Checked { write: false }).await?;
        f.provider
            .answers
            .lock()
            .unwrap()
            .push_back("too long ".repeat(550));
        let env = &f.sandbox;
        during(env, &bot, async {
            let row = receipt(env).await?;
            ensure!(
                row.outcome == Outcome::Blocked(Block::Turn),
                "unexpected outcome {:?}",
                row.outcome
            );
            ensure!(row.charged_at.is_none() && bot.count() == 0 && contacts(&f).1 > 0);
            Ok(())
        })
        .await
    })
    .await
}

fn scheduled_key(env: &Sandbox) -> Result<String> {
    let job: Value = serde_json::from_slice(&fs::read(env.data.join("gateway/wakeup.json"))?)?;
    ensure!(job["fixture"] == true);
    Ok(job["key"].as_str().context("missing wake key")?.to_owned())
}

async fn fire(env: &Sandbox, bot: &Bot, args: &[&str]) -> Result<()> {
    let endpoint = format!("{},{}", bot.address, bot.address);
    let output = process(env, &endpoint, args, "", &Notify::new()).await?;
    let logs = String::from_utf8([output.stdout, output.stderr].concat())?;
    ensure!(
        !logs.contains("PRIVATE_") && !logs.contains("FAKE_PRIVATE") && !logs.contains(SYNTHETIC)
    );
    ensure!(output.status.success(), "scheduled launch failed: {logs}");
    Ok(())
}

async fn wake(env: &Sandbox, bot: &Bot, key: &str) -> Result<()> {
    fire(env, bot, &["gateway", "run", "--scheduled", key]).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_wakeup_only_the_receiver_owner_connects_and_the_next_wakeup_is_idle() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let (f, bot, session) = setup(Reply::Guidance).await?;
        let env = &f.sandbox;
        let key = scheduled_key(env)?;
        bot.state.lock().unwrap().scheduled_reads = Some(0);
        wake(env, &bot, &Uuid::new_v4().to_string()).await?;
        ensure!(contacts(&f) == (0, 0) && bot.state.lock().unwrap().identities == 0);
        // A foreign stop, a guest trying to affect every room and an ordinary
        // question remain queued. None of them grants or revokes authority.
        bot.push(message(1, 60, 60, "off"));
        bot.push(message(2, 90, 90, "off all"));
        bot.push(message(3, 90, 90, "please wait for the inbox"));
        f.provider.pause_answer.store(true, Ordering::SeqCst);
        let first = wake(env, &bot, &key);
        tokio::pin!(first);
        tokio::select! {
            result = &mut first => {
                result?;
                bail!("check-in exited before the provider")
            }
            result = tokio::time::timeout(
                Duration::from_secs(120), f.provider.dispatched.notified()
            ) => result?,
        };
        wake(env, &bot, &key).await?;
        ensure!(bot.count() == 0 && bot.state.lock().unwrap().identities == 1);
        f.provider.release.notify_one();
        first.await?;
        let row = receipt(env).await?;
        ensure!(
            row.outcome == Outcome::Delivered && row.late && row.destination.session == session,
            "unexpected outcome {:?}",
            row.outcome
        );
        ensure!(bot.sent(0, 90).await? == "PUBLIC_HTTP_ANSWER");
        let attempts = contacts(&f);
        wake(env, &bot, &key).await?;
        ensure!(contacts(&f) == attempts && attempts.1 > 0 && bot.count() == 1);
        let script = bot.state.lock().unwrap();
        ensure!(
            script.identities == 1
                && script.scheduled_reads == Some(2)
                && script.polls.is_empty()
                && script.queue.len() == 3
        );
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_cold_pass_respects_off_during_generation_and_idle_removal() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (f, bot, _) = setup(Reply::Guidance).await?;
        let env = &f.sandbox;
        let key = scheduled_key(env)?;
        bot.state.lock().unwrap().scheduled_reads = Some(0);
        f.provider.pause_answer.store(true, Ordering::SeqCst);
        let active = wake(env, &bot, &key);
        tokio::pin!(active);
        tokio::select! {
            result = &mut active => {
                result?;
                bail!("check-in exited before the provider")
            }
            result = tokio::time::timeout(
                Duration::from_secs(120), f.provider.dispatched.notified()
            ) => result?,
        };
        bot.push(message(1, 90, 90, "kuru checkins off"));
        f.provider.release.notify_one();
        active.await?;
        let row = receipt(env).await?;
        ensure!(row.charged_at.is_none() && row.outcome == Outcome::Suppressed(Suppression::Off));
        ensure!(checkin_fixture::policy(&env.data)?.plans().is_empty());
        ensure!(fs::read(env.data.join("gateway/wakeup.json"))? == b"null");
        ensure!(bot.state.lock().unwrap().queue.len() == 1);
        wake(env, &bot, &key).await?;
        ensure!(bot.count() == 0 && bot.state.lock().unwrap().identities == 1);
        Ok(())
    })
    .await
}

fn owner_in_a_new_room(env: &Sandbox) -> Result<()> {
    use kuru_gateway::{Access, Address, Audience, Conversation, Decision, Group};
    let mut access = book(env)?;
    let paired = &access.pairings()[0];
    let project = paired.workspace.clone();
    let owner = Address {
        installation: paired.installation.clone(),
        sender: "91".into(),
        conversation: Conversation {
            audience: Audience::Direct,
            room: "91".into(),
            thread: None,
        },
    };
    let Decision::Invite(code) = access.receive(&owner, true, uuid::Uuid::new_v4(), 1, 1)? else {
        bail!("missing owner invitation");
    };
    access.pair(
        code,
        2,
        project,
        Access {
            own: true,
            approve: false,
        },
    )?;
    access.enable(Group {
        installation: owner.installation,
        room: "-70".into(),
        enabled_at: 3,
    })?;
    fs::write(env.data.join("gateway/access.json"), access.encode()?)?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_live_stop_precedes_the_first_disclosure_even_when_refused() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for refused in [true, false] {
            let (f, bot, _) = setup(Reply::Guidance).await?;
            let env = &f.sandbox;
            let key = scheduled_key(env)?;
            owner_in_a_new_room(env)?;
            bot.state.lock().unwrap().refuse_notice = refused;
            bot.push(message(1, 91, -70, "@KuruBot off all"));
            during(env, &bot, async {
                ensure!(
                    bot.sent(0, -70)
                        .await?
                        .contains("keeps conversation memory")
                );
                if !refused {
                    ensure!(bot.sent(1, -70).await?.contains("check-ins are off"));
                }
                bot.wait(|s| s.queue.is_empty()).await?;
                ensure!(
                    checkin_fixture::policy(&env.data)?.plans().is_empty(),
                    "live stop was acknowledged without ending the plan"
                );
                let access = book(env)?;
                let first = access
                    .bindings()
                    .iter()
                    .find(|b| b.conversation.room == "-70")
                    .context("missing first disclosure")?;
                ensure!(first.disclosed != refused && first.session.is_none());
                Ok(())
            })
            .await?;
            // Even a late copy of the original wake-up cannot start a turn.
            wake(env, &bot, &key).await?;
            ensure!(contacts(&f) == (0, 0) && bot.count() == if refused { 1 } else { 2 });
        }
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_cold_stop_in_a_new_room_never_opens_a_session() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (f, bot, _) = setup(Reply::Guidance).await?;
        let env = &f.sandbox;
        let key = scheduled_key(env)?;
        owner_in_a_new_room(env)?;
        let path = env.data.join("gateway/access.json");
        let before = fs::read(&path)?;
        bot.state.lock().unwrap().scheduled_reads = Some(0);
        bot.push(message(1, 91, -70, "@KuruBot off all"));
        wake(env, &bot, &key).await?;
        let row = receipt(env).await?;
        ensure!(
            row.outcome == Outcome::Suppressed(Suppression::Off) && row.charged_at.is_none(),
            "first stop ignored, outcome {:?}",
            row.outcome
        );
        ensure!(contacts(&f) == (0, 0) && bot.count() == 0);
        ensure!(checkin_fixture::policy(&env.data)?.plans().is_empty());
        ensure!(fs::read(path)? == before);
        ensure!(bot.state.lock().unwrap().queue.len() == 1);
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_unavailable_token_backlog_and_held_stop_never_launch_a_turn() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for case in ["token", "backlog", "off", "managed"] {
            let (f, bot, _) = setup(Reply::Guidance).await?;
            let env = &f.sandbox;
            let key = scheduled_key(env)?;
            bot.state.lock().unwrap().scheduled_reads = Some(0);
            match case {
                "token" => {
                    // The selected synthetic profile has no account without
                    // its fixture endpoint. It can never open native storage.
                    invoke(env, &["run", "--scheduled", &key], b"", true).await?;
                }
                "managed" => {
                    // Simulate an explicit managed policy recorded at review.
                    // The worker launches without that shell environment.
                    // A higher priority user array replaces managed defaults.
                    // Keep this case governed only by the recorded deny list.
                    let settings = env.root.path().join("config/kuru/config.toml");
                    let mut config =
                        toml::from_str::<toml::Table>(&fs::read_to_string(&settings)?)?;
                    config
                        .remove("permissions")
                        .context("missing permission fixture")?;
                    fs::write(&settings, toml::to_string(&config)?)?;
                    let file = env.root.path().canonicalize()?.join("managed.toml");
                    fs::write(
                        &file,
                        "[[defaults.permissions]]\naction = 'deny'\nselector = {kind='checkin'}\n",
                    )?;
                    let path = env.data.join("gateway/wakeup.json");
                    let mut job: Value = serde_json::from_slice(&fs::read(&path)?)?;
                    job["managed"] = json!(file);
                    fs::write(&path, serde_json::to_vec(&job)?)?;
                    wake(env, &bot, &key).await?;
                }
                _ => {
                    if case == "backlog" {
                        for n in 1..=100 {
                            bot.push(message(n, 90, 90, "wait for an ordinary receiver"));
                        }
                    } else {
                        bot.push(message(1, 90, 90, "off"));
                        let mut stale = message(2, 90, 90, "off");
                        stale["message"]["date"] = json!(1);
                        bot.push(stale);
                    }
                    wake(env, &bot, &key).await?;
                }
            }
            let row = receipt(env).await?;
            ensure!(
                row.charged_at.is_none()
                    && (if case == "off" {
                        row.outcome == Outcome::Suppressed(Suppression::Off)
                    } else {
                        matches!(row.outcome, Outcome::Blocked(_))
                    }),
                "{case} unexpectedly sent"
            );
            if case == "managed" {
                ensure!(
                    row.outcome == Outcome::Blocked(Block::Permission),
                    "unexpected policy outcome {:?}",
                    row.outcome
                );
            }
            ensure!(contacts(&f) == (0, 0) && bot.count() == 0);
            ensure!(checkin_fixture::policy(&env.data)?.plans().is_empty() == (case == "off"));
        }
        Ok(())
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checkin_approved_terminal_job_runs_the_recorded_arguments_after_a_restart() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use crate::gateway_review::{consent, finish, wait};
        let (f, bot, session) = setup(Reply::Guidance).await?;
        let env = &f.sandbox;
        let id = checkin_fixture::policy(&env.data)?.plans()[0]
            .destination
            .binding;
        invoke(env, &["checkins", "off", "all"], b"", true).await?;
        let mut tty = consent(env, "register", &id.to_string(), "30", "ask about testing")?;
        tty.send(b"y\r")?;
        wait(&mut tty, &["Enabled check-ins"])?;
        finish(&mut tty, true)?;
        let dir = env.data.join("gateway");
        let launch: Value = serde_json::from_slice(&fs::read(dir.join("scheduler.fixture"))?)?;
        ensure!(
            std::path::Path::new(launch["program"].as_str().context("missing executable")?)
                .canonicalize()?
                == std::path::Path::new(env!("CARGO_BIN_EXE_kuru")).canonicalize()?
        );
        let args: Vec<String> = serde_json::from_value(launch["args"].clone())?;
        let args = args.iter().map(String::as_str).collect::<Vec<_>>();
        let key = scheduled_key(env)?;
        ensure!(
            args == [
                "--profile",
                "default",
                "--data-dir",
                env.data.canonicalize()?.to_str().context("fixture path")?,
                "gateway",
                "run",
                "--scheduled",
                &key
            ]
        );
        // Start the exact arguments the scheduler captured.
        fire(env, &bot, &args).await?;
        ensure!(bot.state.lock().unwrap().identities == 0);
        // Simulate having slept through several intervals. The real local
        // enrollment supplies destination, cap, cadence, purpose and job.
        let stored = checkin_fixture::policy(&env.data)?;
        let plan = &stored.plans()[0];
        let mut due = kuru_gateway::checkins::Checkins::empty();
        due.set_limits(stored.limits())?;
        let book = Book::decode(&fs::read(dir.join("access.json"))?)?;
        due.enable(
            &book,
            plan.destination.binding,
            plan.purpose.clone(),
            plan.minutes,
            plan.enabled_at - 10_800,
        )?;
        // Enrollment seals this record. Simulate a changed clock by
        // replacing it through the same private publication boundary.
        use kuru_platform::fs::{Directory, NameRetention, Privacy, Publication, seal_private};
        use std::{ffi::OsStr, io::Write};
        let gateway = Directory::open(&dir, Privacy::OwnerOnly, NameRetention::Movable)?;
        let stage = OsStr::new("simulated-clock");
        let mut file = gateway.create_new(stage)?;
        file.write_all(&due.encode()?)?;
        seal_private(&file, false)?;
        gateway.publish_file(
            &gateway,
            stage,
            &file,
            OsStr::new("checkins.json"),
            Publication::ReplaceRegular,
        )?;
        drop(file);
        drop(gateway);
        bot.state.lock().unwrap().scheduled_reads = Some(0);
        fire(env, &bot, &args).await?;
        let row = receipt(env).await?;
        ensure!(
            row.outcome == Outcome::Delivered && row.destination.session == session && row.late
        );
        ensure!(bot.count() == 1 && bot.sent(0, 90).await? == "PUBLIC_HTTP_ANSWER");
        ensure!(
            f.provider
                .requests
                .lock()
                .unwrap()
                .iter()
                .any(|r| r.to_string().contains("ask about testing"))
        );
        invoke(env, &["checkins", "off", "all"], b"", true).await?;
        fire(env, &bot, &args).await?;
        ensure!(bot.count() == 1 && bot.state.lock().unwrap().identities == 1);
        Ok(())
    })
    .await
}
