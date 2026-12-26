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
    let bot = Bot::start().await?;
    bot.state.lock().unwrap().immediate_idle = true;
    Ok((f, bot, selected))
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
