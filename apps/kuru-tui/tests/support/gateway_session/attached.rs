//! The terminal keeps its native lease and draft throughout an attached delivery.
use super::*;
#[cfg(unix)]
use crate::{EXIT_TIMEOUT, READY_TIMEOUT, Terminal, gateway_review};

#[cfg(windows)]
#[allow(
    dead_code,
    reason = "the CLI suite uses only the attached session paths of the ConPTY driver"
)]
#[path = "../windows_terminal.rs"]
mod terminal;
#[cfg(windows)]
use terminal::{EXIT as EXIT_TIMEOUT, READY as READY_TIMEOUT, Terminal};

#[cfg(windows)]
fn spawn(env: &Sandbox, label: &str, args: &[&str]) -> Result<Terminal> {
    let root = env.root.path();
    for directory in ["home", "local", "tmp"] {
        fs::create_dir_all(root.join(directory))?;
    }
    let mut environment = terminal::app_environment(root, &root.join("config"))?;
    environment.insert(
        kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV.into(),
        env.root
            .owner_diagnostic_path()
            .to_string_lossy()
            .into_owned(),
    );
    environment.insert("KURU_FIXTURE_KEY".into(), "fixture".into());
    environment.insert("NO_PROXY".into(), "*".into());
    environment.insert("KURU_CHECKIN_SCHEDULER_FIXTURE".into(), "record".into());
    let mut params = vec![
        "-C".to_owned(),
        env.project.to_string_lossy().into_owned(),
        "--data-dir".into(),
        env.data.to_string_lossy().into_owned(),
    ];
    params.extend(args.iter().map(|arg| arg.to_string()));
    Terminal::spawn(
        &root.join(label),
        json!({
            "mode":"app", "binary":env!("CARGO_BIN_EXE_kuru"), "args":params,
            "environment":environment, "cwd":env.project
        }),
        38,
        130,
    )
}

fn frame(tty: &mut Terminal, draft: &str, words: &[&str]) -> Result<()> {
    #[cfg(unix)]
    {
        let mut expected = words.to_vec();
        if !draft.is_empty() {
            expected.push(draft);
        }
        tty.wait_composer_frame(&expected, READY_TIMEOUT)
    }
    #[cfg(windows)]
    tty.wait(
        &format!("completed composer with {draft:?} and {words:?}"),
        READY_TIMEOUT,
        |tty| {
            terminal::composer_frame_ready(tty.frame(), draft)
                && words.iter().all(|word| tty.screen().contains(word))
        },
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_with_terminal_reviews_only_at_the_appointed_account_and_replays_once() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        tokio::time::timeout(Duration::from_secs(300), Box::pin(live())).await?
    })
    .await
}

fn bind(env: &Sandbox, selected: &str) -> Result<()> {
    let row = book(env)?
        .bindings()
        .iter()
        .find(|b| b.conversation.room == "91")
        .context("missing guest binding")?
        .id
        .to_string();
    let words = [
        "Gateway audience review",
        selected,
        "account 91 (guest)",
        "Redirect this conversation? [y/N]",
    ];
    #[cfg(unix)]
    {
        let mut inspect = gateway_review::start(env, "live-attach", &["bind", &row, selected])?;
        gateway_review::wait(&mut inspect, &words)?;
        inspect.send(b"y\r")?;
        gateway_review::wait(&mut inspect, &["Redirected."])?;
        gateway_review::finish(&mut inspect, true)
    }
    #[cfg(windows)]
    {
        let mut inspect = spawn(env, "live-attach", &["gateway", "bind", &row, selected])?;
        inspect.text(&words, READY_TIMEOUT)?;
        inspect.send(b"y\r")?;
        inspect.text(&["Redirected."], READY_TIMEOUT)?;
        ensure!(inspect.finish(EXIT_TIMEOUT)?["status"] == 0);
        Ok(())
    }
}

#[cfg(unix)]
fn owner(env: &Sandbox, selected: &str) -> Result<Terminal> {
    let mut cmd = env.command("responses");
    cmd.args(["--resume", selected])
        .env("KURU_FIXTURE_KEY", "fixture")
        .env("NO_PROXY", "*")
        .env_remove("OPENAI_API_KEY")
        .env_remove("KURU_MANAGED_CONFIG");
    Terminal::spawn(cmd, 36, 112)
}

#[cfg(windows)]
fn owner(env: &Sandbox, selected: &str) -> Result<Terminal> {
    spawn(
        env,
        "live-owner",
        &[
            "--provider",
            "responses",
            "--no-dream",
            "--resume",
            selected,
        ],
    )
}

async fn live() -> Result<()> {
    let f = fixture("ask").await?;
    let env = &f.sandbox;
    let selected = seed(env).await?;
    let mut tty = owner(env, &selected)?;
    frame(&mut tty, "", &["↵ send"])?;
    tty.send(b"LOCAL_DRAFT")?;
    frame(&mut tty, "LOCAL_DRAFT", &[])?;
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
        // The next poll confirms the receiver finished saving the disclosure
        // before bind takes the same access lock.
        bot.wait(|s| s.queue.is_empty()).await?;
        bind(env, &selected)?;
        let delivery = message(15, 91, 91, "/quit literal-channel");
        let offer = bot.expect(delivery.clone(), 90, "Kuru tool review").await?;
        frame(
            &mut tty,
            "LOCAL_DRAFT",
            &["via telegram", "dm:91", "literal-channel"],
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
        frame(&mut tty, "LOCAL_DRAFT", &["PUBLIC_HTTP_ANSWER", "↵ send"])?;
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
    const CONTINUED: &str = "LOCAL_DRAFT_CONTINUE";
    frame(
        &mut tty,
        CONTINUED,
        &["PUBLIC_HTTP_ANSWER", "2 turns", "↵ send"],
    )?;
    ensure!(tty.screen().matches("literal-channel").count() == 1);
    #[cfg(unix)]
    tty.send(&[0x7f; CONTINUED.len()])?;
    #[cfg(windows)]
    for _ in 0..CONTINUED.len() {
        use crossterm::event::{KeyCode, KeyModifiers};
        tty.committed_key(KeyCode::Backspace, KeyModifiers::NONE)?;
    }
    frame(&mut tty, "", &["What shall we explore or build?", "↵ send"])?;
    #[cfg(unix)]
    {
        tty.submit("/quit")?;
        tty.wait_exit(EXIT_TIMEOUT)?;
        tty.assert_restored()?;
    }
    #[cfg(windows)]
    {
        tty.send(b"/quit")?;
        tty.composer("/quit")?;
        tty.send(b"\r")?;
        ensure!(tty.finish(EXIT_TIMEOUT)?["status"] == 0);
    }
    Ok(())
}
