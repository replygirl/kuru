//! A real terminal and a separate stdio process against the same driver.
use super::*;
use crate::terminal::{READY_TIMEOUT, Terminal};

async fn attach(env: &Sandbox) -> Result<(Terminal, Surface, String)> {
    let mut seed = Surface::start(env, &["control", "host"]).await?;
    let (hello, _) = seed.hello().await?;
    let session = hello["session"].as_str().context("session ID")?.to_owned();
    seed.detach().await?.finish(Ok(())).await?;
    let mut command = env.command();
    command
        .args(["--resume", &session])
        .env("KURU_REDUCED_MOTION", "1");
    let mut tty = Terminal::spawn(command, 36, 112)?;
    tty.wait_idle()?;
    let mut other = Surface::start(env, &["control", "attach", &session]).await?;
    let (hello, snapshot) = other.hello().await?;
    ensure!(
        hello["submit"] == false && snapshot["session"] == session,
        "{hello}"
    );
    let rejected = other
        .call("turn.submit", json!({"prompt":"cannot do this yet"}))
        .await?;
    ensure!(rejected["error"]["code"] == -32003, "{rejected}");
    tty.submit("/clients")?;
    let id = hello["client"].as_str().context("client ID")?;
    tty.wait_composer_frame(&[id, "watching only"], READY_TIMEOUT)?;
    tty.submit(&format!("/clients allow {}", &id[..8]))?;
    let grant = other
        .expect("control.event", |event| event["kind"] == "access")
        .await?;
    ensure!(
        grant["detail"]["client"] == id && grant["detail"]["submit"] == true,
        "{grant}"
    );
    tty.wait_composer_frame(&["can submit, add and cancel"], READY_TIMEOUT)?;
    Ok((tty, other, session))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_control_keeps_one_order_and_returns_only_its_own_draft() -> Result<()> {
    let env = Sandbox::warmed().await;
    timeout(Duration::from_secs(210), async {
        let listener = blocked(&env).await?;
        let (mut terminal, mut editor, _) = attach(&env).await?;
        // A transport prompt never reaches the local command registry.
        let turn = editor.submit("/quit", false).await?;
        let held = terminal
            .drain_until(READY_TIMEOUT, reached(&listener))
            .await?;
        terminal.wait_composer_frame(&["/quit", "F9 queue"], READY_TIMEOUT)?;
        let other = editor.submit("PRIVATE_EDITOR_DRAFT", true).await?;
        terminal.send(b"LOCAL_DRAFT\x1b[20~")?;
        terminal.wait_composer_frame(&["Queue", "2 you"], READY_TIMEOUT)?;
        let state = editor.call("session.snapshot", json!({})).await?;
        let order = &state["result"]["queue"];
        ensure!(
            order[0]["id"] == other
                && order[1]["id"].is_string()
                && order[0]["client"] != order[1]["client"]
                && !state.to_string().contains("LOCAL_DRAFT"),
            "{state}"
        );
        ensure!(
            editor.call("turn.cancel", json!({"turn":turn})).await?["result"]["requested"] == true
        );
        ensure!(editor.terminal(&turn).await?["status"] == "cancelled");
        drop(held);
        editor.receipt(&other, "returned").await?;
        terminal.wait_composer_frame(&["LOCAL_DRAFT", "↵ send"], READY_TIMEOUT)?;
        ensure!(!terminal.screen().contains("PRIVATE_EDITOR_DRAFT"));
        terminal.send(b"\r")?;
        let admitted = editor
            .expect("control.event", |p| {
                p["kind"] == "started" && p["turn"] != turn
            })
            .await?;
        terminal
            .drain_until(READY_TIMEOUT, reached(&listener))
            .await?
            .write_all(b"ok\n")
            .await?;
        let result = editor.terminal(&admitted["turn"]).await?;
        ensure!(result["status"] == "completed", "{result}");
        terminal.wait_idle()?;
        editor.detach().await?.finish(Ok(())).await?;
        terminal.submit("/quit")?;
        terminal.wait_exit(READY_TIMEOUT)?;
        terminal.assert_restored()
    })
    .await
    .context("terminal and editor order")?
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_control_detaches_without_cancelling_the_accepted_turn() -> Result<()> {
    let env = Sandbox::warmed().await;
    timeout(Duration::from_secs(210), async {
        let listener = blocked(&env).await?;
        let (mut terminal, mut editor, session) = attach(&env).await?;
        terminal.submit("finish this even when I leave")?;
        let mut held = terminal
            .drain_until(READY_TIMEOUT, reached(&listener))
            .await?;
        let event = editor
            .expect("control.event", |e| e["kind"] == "started")
            .await?;
        terminal.wait_composer_frame(&["F9 queue"], READY_TIMEOUT)?;
        let previous = terminal.output.len();
        terminal.send(b"/quit\r")?;
        terminal.wait(
            "terminal released before settlement",
            READY_TIMEOUT,
            |tty| {
                Ok(tty.output[previous..]
                    .windows(8)
                    .any(|v| v == b"\x1b[?1049l"))
            },
        )?;
        held.write_all(b"ok\n").await?;
        let result = editor.terminal(&event["turn"]).await?;
        ensure!(result["status"] == "completed", "{result}");
        editor.detach().await?.finish(Ok(())).await?;
        terminal.wait_exit(READY_TIMEOUT)?;
        terminal.assert_restored()?;
        let mut next = Surface::start(&env, &["control", "host", "--resume", &session]).await?;
        let (_, snapshot) = next.hello().await?;
        ensure!(snapshot["answer"] == result["answer"], "{snapshot}");
        next.detach().await?.finish(Ok(())).await?;
        Ok(())
    })
    .await
    .context("terminal departure")?
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_control_changes_session_only_after_detach_and_rotates_the_endpoint() -> Result<()>
{
    let env = Sandbox::warmed().await;
    timeout(Duration::from_secs(210), async {
        let (mut terminal, mut editor, first) = attach(&env).await?;
        terminal.submit("/new")?;
        terminal.wait_composer_frame(
            &["Detach other clients before changing sessions", "↵ send"],
            READY_TIMEOUT,
        )?;
        let before = editor.call("session.snapshot", json!({})).await?;
        ensure!(before["result"]["session"] == first);
        editor.detach().await?.finish(Ok(())).await?;
        terminal.submit("/new")?;
        terminal.wait_composer_frame(&["Created session", "↵ send"], READY_TIMEOUT)?;
        terminal.submit("/clients")?;
        terminal.wait_composer_frame(
            &["this terminal", "/clients revoke ID", "↵ send"],
            READY_TIMEOUT,
        )?;
        let screen = terminal.screen();
        let next = screen
            .lines()
            .find_map(|line| {
                line.split_once("Session ")
                    .and_then(|(_, tail)| tail.split_whitespace().next())
                    .and_then(|id| uuid::Uuid::parse_str(id).ok())
            })
            .with_context(|| format!("new session missing from the terminal: {screen}"))?
            .to_string();
        ensure!(next != first);
        ensure!(!env.run(&["control", "attach", &first]).status.success());
        let mut observer = Surface::start(&env, &["control", "attach", &next]).await?;
        let (hello, snapshot) = observer.hello().await?;
        ensure!(
            hello["submit"] == false
                && snapshot["session"] == next
                && snapshot["generation"] != before["result"]["generation"]
        );
        observer.detach().await?.finish(Ok(())).await?;
        terminal.submit("/quit")?;
        terminal.wait_exit(READY_TIMEOUT)?;
        terminal.assert_restored()
    })
    .await
    .context("rotate the shared terminal session")?
}

/// `/retry` runs a turn, so everyone attached must be able to follow it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_retry_shows_attached_clients_the_same_turn_and_answer() -> Result<()> {
    let env = Sandbox::warmed().await;
    timeout(Duration::from_secs(210), async {
        let listener = blocked(&env).await?;
        let (mut terminal, mut editor, _) = attach(&env).await?;
        terminal.submit("try this again")?;
        let held = terminal
            .drain_until(READY_TIMEOUT, reached(&listener))
            .await?;
        let turn = editor
            .expect("control.event", |e| e["kind"] == "started")
            .await?["turn"]
            .clone();
        terminal.send(b"\x1b")?;
        ensure!(editor.terminal(&turn).await?["status"] == "cancelled");
        drop(held);
        terminal.wait_composer_frame(&["Turn interrupted", "↵ send"], READY_TIMEOUT)?;
        for reused in [false, true] {
            terminal.submit("/retry")?;
            if !reused {
                terminal
                    .drain_until(READY_TIMEOUT, reached(&listener))
                    .await?
                    .write_all(b"ok\n")
                    .await?;
            }
            let started = editor
                .expect("control.event", |e| e["kind"] == "started")
                .await?;
            ensure!(started["turn"] == turn, "{started}");
            let result = editor.terminal(&turn).await?;
            ensure!(
                result["status"] == "completed" && result["reused"] == reused,
                "{result}"
            );
            let state = editor.call("session.snapshot", json!({})).await?;
            ensure!(
                state["result"]["answer"] == result["answer"]
                    && state["result"]["settled"]["status"] == "completed",
                "{state}"
            );
            if reused {
                terminal.wait_composer_frame(&["Stored result reused", "↵ send"], READY_TIMEOUT)?;
            } else {
                terminal.wait_composer_frame(&["[demo]", "↵ send"], READY_TIMEOUT)?;
            }
            let screen = terminal.screen();
            let prompts = screen
                .lines()
                .filter(|line| line.trim_start().starts_with("try this again"))
                .count();
            ensure!(
                prompts == 1 && screen.matches("0 in   0 out").count() == 1,
                "{screen}"
            );
        }
        editor.detach().await?.finish(Ok(())).await?;
        terminal.submit("/quit")?;
        terminal.wait_exit(READY_TIMEOUT)?;
        terminal.assert_restored()
    })
    .await
    .context("retry with an attached editor")?
}

/// The person can still allow one use of a scope that is too long to show.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_asks_once_when_the_exact_scope_cannot_be_shown() -> Result<()> {
    let env = Sandbox::warmed().await;
    timeout(Duration::from_secs(210), async {
        let target: &'static str = format!("{0}/{0}/{0}.txt", "a".repeat(180)).leak();
        let path = env.project.join(target);
        std::fs::create_dir_all(path.parent().context("nested target")?)?;
        let fixture = rpc::WriteFixture::start(&env, "ask", target).await?;
        let mut command = env.command_for("responses");
        command
            .env("KURU_MCP_FIXTURE_KEY", "PRIVATE_FAKE_KEY")
            .env("KURU_REDUCED_MOTION", "1");
        let mut terminal = Terminal::spawn(command, 36, 112)?;
        terminal.submit("write a file")?;
        terminal.wait_composer_frame(
            &[
                "Permission request · Once only",
                "cannot be shown safely and completely",
                "1 once · 4 deny",
                "Session/Always unavailable",
            ],
            READY_TIMEOUT,
        )?;
        terminal.send(b"\x1b2")?;
        ensure!(!path.exists(), "a refused choice allowed the write");
        terminal.send(b"\x1b1")?;
        terminal.wait_composer_frame(&["Final answer", "↵ send"], READY_TIMEOUT)?;
        ensure!(std::fs::read_to_string(&path)? == "PRIVATE_FILE_DATA");
        terminal.submit("/quit")?;
        terminal.wait_exit(READY_TIMEOUT)?;
        terminal.assert_restored()?;
        ensure!(!fixture.finish().await);
        Ok(())
    })
    .await
    .context("once-only terminal review")?
}
