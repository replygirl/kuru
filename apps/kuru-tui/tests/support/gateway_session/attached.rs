//! The terminal keeps its native lease and draft throughout an attached delivery.
use super::*;
use crate::{EXIT_TIMEOUT, READY_TIMEOUT, Terminal, gateway_review};
use kuru_memory::{MemoryStore, project::Project};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_with_terminal_reviews_only_at_the_appointed_account_and_replays_once() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        tokio::time::timeout(Duration::from_secs(300), Box::pin(live())).await?
    })
    .await
}

async fn seed(env: &Sandbox) -> Result<String> {
    let project = Project::from_cwd(&env.project).await?;
    let options =
        kuru_memory::test_support::warmed_open_options(env.data.clone(), project.scope()).await?;
    let store = MemoryStore::open(options).await?;
    let mut harness = kuru_runtime::Harness::new(
        kuru_core::Config {
            provider: "demo".into(),
            model: "demo".into(),
            mode: kuru_core::Mode::Freudian,
            dream_on_exit: false,
            dream_every: 0,
            max_rounds: 1,
            ..Default::default()
        },
        &env.project,
        store.clone(),
        Arc::new(kuru_connectors::DemoProvider),
        None,
    )
    .await?;
    let selected = harness.session.id.clone();
    harness.run("locally seeded").await?;
    harness.shutdown(false).await?;
    drop(harness);
    store.close().await?;
    Ok(selected)
}

fn bind(env: &Sandbox, selected: &str) -> Result<()> {
    let row = book(env)?
        .bindings()
        .iter()
        .find(|b| b.conversation.room == "91")
        .context("missing guest binding")?
        .id
        .to_string();
    let mut inspect = gateway_review::start(env, "live-attach", &["bind", &row, selected])?;
    gateway_review::wait(
        &mut inspect,
        &[
            "Gateway audience review",
            selected,
            "account 91 (guest)",
            "Redirect this conversation? [y/N]",
        ],
    )?;
    inspect.send(b"y\r")?;
    gateway_review::wait(&mut inspect, &["Redirected."])?;
    gateway_review::finish(&mut inspect, true)
}

async fn live() -> Result<()> {
    let f = fixture("ask").await?;
    let env = &f.sandbox;
    let selected = seed(env).await?;
    let mut cmd = env.command("responses");
    cmd.args(["--resume", &selected])
        .env("KURU_FIXTURE_KEY", "fixture")
        .env("NO_PROXY", "*")
        .env_remove("OPENAI_API_KEY")
        .env_remove("KURU_MANAGED_CONFIG");
    let mut tty = Terminal::spawn(cmd, 36, 112)?;
    tty.wait_idle()?;
    tty.send(b"LOCAL_DRAFT")?;
    tty.wait_composer_frame(&["LOCAL_DRAFT"], READY_TIMEOUT)?;
    let bot = Bot::start().await?;
    let effect = env.project.join("effect.txt");
    let delivery = during(env, &bot, async {
        bot.wait(|s| !s.polls.is_empty()).await?;
        pair(env, &bot, 11, 90, true).await?;
        pair(env, &bot, 12, 91, false).await?;
        bot.expect(message(13, 90, 90, "kuru status"), 90, "Telegram can see")
            .await?;
        bot.expect(message(14, 91, 91, "kuru status"), 91, "Telegram can see")
            .await?;
        bind(env, &selected)?;
        let delivery = message(15, 91, 91, "/quit literal-channel");
        let offer = bot.expect(delivery.clone(), 90, "Kuru tool review").await?;
        tty.wait_composer_frame(
            &["via telegram", "dm:91", "literal-channel", "LOCAL_DRAFT"],
            READY_TIMEOUT,
        )?;
        ensure!(!tty.screen().contains("Permission request") && !effect.exists());
        let answer = bot.count() + 1;
        let allow = offer
            .lines()
            .find(|s| s.starts_with("kuru allow "))
            .context("missing once choice")?;
        bot.expect(message(16, 90, 90, allow), 90, "Decision received")
            .await?;
        ensure!(bot.sent(answer, 91).await? == "PUBLIC_HTTP_ANSWER");
        tty.wait_composer_frame(
            &["PUBLIC_HTTP_ANSWER", "LOCAL_DRAFT", "↵ send"],
            READY_TIMEOUT,
        )?;
        ensure!(fs::read_to_string(&effect)?.contains("PRIVATE_TOOL_BODY"));
        bot.wait(|s| s.queue.is_empty()).await?;
        Ok(delivery)
    })
    .await?;
    let old = contacts(&f);
    fs::write(&effect, "already written")?;
    let second = Bot::start().await?;
    during(env, &second, async {
        second
            .expect(delivery, 91, "Recovered previous result")
            .await?;
        Ok(())
    })
    .await?;
    ensure!(contacts(&f) == old && fs::read_to_string(&effect)? == "already written");
    // An edit begun after the remote receipt proves this frame is current.
    tty.send(b"_CONTINUE")?;
    tty.wait_composer_frame(
        &[
            "LOCAL_DRAFT_CONTINUE",
            "PUBLIC_HTTP_ANSWER",
            "2 turns",
            "↵ send",
        ],
        READY_TIMEOUT,
    )?;
    ensure!(tty.screen().matches("literal-channel").count() == 1);
    tty.send(&[0x7f; "LOCAL_DRAFT_CONTINUE".len()])?;
    tty.wait_composer_frame(
        &["What shall we explore or build?", "↵ send"],
        READY_TIMEOUT,
    )?;
    tty.submit("/quit")?;
    tty.wait_exit(EXIT_TIMEOUT)?;
    Ok(())
}
