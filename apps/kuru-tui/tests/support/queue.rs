//! A native terminal drives the real event loop. No speaking request can
//! complete until the test has inspected the queue and released it.

#[cfg(windows)]
use super::{EXIT, ProviderServer as Server, READY, SERIAL};
#[cfg(unix)]
use super::{EXIT_TIMEOUT as EXIT, READY_TIMEOUT as READY, Server};
use super::{Sandbox, Terminal};
use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};

struct Request {
    body: Value,
    finish: oneshot::Sender<Option<&'static str>>,
}

async fn respond(State(tx): State<mpsc::Sender<Request>>, Json(body): Json<Value>) -> Response {
    let speaking = body["instructions"]
        .as_str()
        .is_some_and(|s| s.contains("Phase: speak and act"));
    let text = if speaking {
        let (finish, wait) = oneshot::channel();
        if tx.send(Request { body, finish }).await.is_err() {
            return StatusCode::GONE.into_response();
        }
        let Ok(Some(text)) = wait.await else {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error":{"message":"fixture refused this request"}})),
            )
                .into_response();
        };
        text
    } else {
        "peer"
    };
    let output = if let Some(content) = text.strip_prefix("write:") {
        json!([{"type":"function_call","call_id":content,"name":"file_write",
            "arguments":json!({"path":"queued.txt","content":content}).to_string()}])
    } else {
        json!([{"type":"message","content":[{"type":"output_text","text":text}]}])
    };
    let event = json!({"type":"response.completed","response":{
        "id":"test-queue","status":"completed",
        "output":output,
        "usage":{"input_tokens":8,"output_tokens":5}
    }});
    (
        [("content-type", "text/event-stream")],
        format!("data: {event}\n\n"),
    )
        .into_response()
}

async fn launch(sandbox: &Sandbox) -> Result<(Terminal, mpsc::Receiver<Request>, Server)> {
    launch_with_hints(sandbox, &[]).await
}

async fn launch_with_hints(
    sandbox: &Sandbox,
    hints: &[(&str, &str)],
) -> Result<(Terminal, mpsc::Receiver<Request>, Server)> {
    let (tx, rx) = mpsc::channel(8);
    let router = Router::new()
        .route(
            "/v1/models",
            get(|| async { Json(json!({"data":[{"id":"fixture"},{"id":"later"}]})) }),
        )
        .route("/v1/responses", post(respond))
        .with_state(tx);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    #[cfg(unix)]
    let config = sandbox.root.path().join("queued.toml");
    #[cfg(windows)]
    let config = sandbox.root.join("queued.toml");
    std::fs::write(
        &config,
        format!(
            "api_base='http://{}/v1'\napi_key_env='KURU_QUEUE_KEY'\nmax_rounds=3\n",
            listener.local_addr()?
        ),
    )?;
    let server = Server(tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap()
    }));
    let args = [
        "--model",
        "fixture",
        "--mode",
        "freudian",
        "--config",
        config.to_str().context("fixture path")?,
    ];
    #[cfg(unix)]
    let terminal = {
        let mut command = sandbox.command("responses");
        for key in [
            "TERM_PROGRAM",
            "TMUX",
            "STY",
            "ZELLIJ",
            "KITTY_WINDOW_ID",
            "ITERM_SESSION_ID",
            "WEZTERM_PANE",
            "GHOSTTY_RESOURCES_DIR",
        ] {
            command.env_remove(key);
        }
        command
            .args(args)
            .envs(hints.iter().copied())
            .env("KURU_QUEUE_KEY", "fixture")
            .env("KURU_REDUCED_MOTION", "1");
        let mut terminal = Terminal::spawn(command, 34, 100)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        terminal
    };
    #[cfg(windows)]
    let terminal = {
        let mut overrides = vec![("KURU_QUEUE_KEY", "fixture")];
        overrides.extend_from_slice(hints);
        let mut terminal =
            sandbox.start("native-queue", "app", &args, true, "responses", &overrides)?;
        terminal.frame_text(&["↵ send"], sandbox.startup)?;
        terminal
    };
    Ok((terminal, rx, server))
}

async fn start(sandbox: &Sandbox) -> Result<(Terminal, mpsc::Receiver<Request>, Server)> {
    let (mut terminal, rx, server) = launch(sandbox).await?;
    terminal.send(b"opening thought\r")?;
    Ok((terminal, rx, server))
}

fn contains(value: &Value, expected: &str) -> bool {
    match value {
        Value::String(s) => s == expected,
        Value::Object(fields) => fields.values().any(|v| contains(v, expected)),
        Value::Array(items) => items.iter().any(|v| contains(v, expected)),
        _ => false,
    }
}

fn next(
    terminal: &mut Terminal,
    rx: &mut mpsc::Receiver<Request>,
    prompt: &str,
    model: &str,
) -> Result<oneshot::Sender<Option<&'static str>>> {
    // The PTY reader has a bounded queue. Drain frames while a turn
    // approaches the provider, including tool-card and review redraws.
    let description = format!("waiting for turn {prompt:?}");
    #[cfg(unix)]
    terminal.wait(
        &description,
        READY,
        |_| Ok(!rx.is_empty() || rx.is_closed()),
    )?;
    #[cfg(windows)]
    terminal.wait(&description, READY, |_| !rx.is_empty() || rx.is_closed())?;
    let request = rx.try_recv().context("fixture shut down")?;
    ensure!(
        request.body["model"] == model && contains(&request.body["input"], prompt),
        "expected separate turn {prompt:?} on {model}, got {}",
        request.body
    );
    ensure!(
        !request.body.to_string().contains("DISCARD_THIS")
            && !request.body.to_string().contains("MENTION_PRIVATE_BODY"),
        "discarded text or file contents escaped into the provider request"
    );
    ensure!(
        rx.is_empty(),
        "another turn arrived before this one settled"
    );
    Ok(request.finish)
}

fn frame(terminal: &mut Terminal, words: &[&str]) -> Result<()> {
    #[cfg(unix)]
    return terminal.wait_composer_frame(words, READY);
    #[cfg(windows)]
    return terminal.frame_text(words, READY);
}

fn quit(terminal: &mut Terminal) -> Result<()> {
    terminal.send(b"/quit\r")?;
    finish(terminal)
}

fn finish(terminal: &mut Terminal) -> Result<()> {
    #[cfg(unix)]
    {
        terminal.wait_exit(EXIT)?;
        terminal.assert_restored()?;
    }
    #[cfg(windows)]
    assert_eq!(terminal.finish(EXIT)?["status"], 0);
    Ok(())
}

#[path = "mentions.rs"]
mod mentions;
#[path = "notifications.rs"]
mod notifications;
#[path = "palette.rs"]
mod palette;
#[path = "themes.rs"]
mod themes;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_queue_turns_in_order_discard_and_apply_model_between_entries() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let (mut terminal, mut requests, _server) = start(&sandbox).await?;
        let opening = next(&mut terminal, &mut requests, "opening thought", "fixture")?;
        frame(&mut terminal, &["F9 queue"])?;
        terminal.send(b"first queued\rDISCARD_THIS\r/model later\r")?;
        frame(
            &mut terminal,
            &["Queued 3", "first queued", "DISCARD_THIS", "/model later"],
        )?;
        #[cfg(unix)]
        terminal.send(b"\x1bk\x1bd")?;
        #[cfg(windows)]
        for key in ['k', 'd'] {
            terminal.committed_key(
                crossterm::event::KeyCode::Char(key),
                crossterm::event::KeyModifiers::ALT,
            )?;
        }
        frame(&mut terminal, &["Queued 2", "first queued", "/model later"])?;
        ensure!(!terminal.screen().contains("DISCARD_THIS"));
        terminal.send(b"last queued")?;
        #[cfg(unix)]
        terminal.send(b"\x1b[20~")?;
        #[cfg(windows)]
        terminal.committed_key(
            crossterm::event::KeyCode::F(9),
            crossterm::event::KeyModifiers::NONE,
        )?;
        frame(&mut terminal, &["Queued 3", "last queued"])?;
        ensure!(requests.is_empty());
        opening.send(Some("OPENING_DONE")).unwrap();
        let first = next(&mut terminal, &mut requests, "first queued", "fixture")?;
        frame(
            &mut terminal,
            &["OPENING_DONE", "Queued 2", "/model later", "last queued"],
        )?;
        first.send(Some("FIRST_DONE")).unwrap();
        let last = next(&mut terminal, &mut requests, "last queued", "later")?;
        frame(&mut terminal, &["FIRST_DONE", "F9 queue"])?;
        ensure!(!terminal.screen().contains("Queued "));
        last.send(Some("LAST_DONE")).unwrap();
        frame(&mut terminal, &["LAST_DONE", "↵ send"])?;
        ensure!(!terminal.screen().contains("DISCARD_THIS"));
        #[cfg(unix)]
        {
            terminal.send(b"\x1b[A")?;
            frame(&mut terminal, &["history 1/3", "last queued"])?;
            terminal.send(b"\x1b[A")?;
            frame(&mut terminal, &["history 2/3", "first queued"])?;
            terminal.send(b"\x1b[A")?;
            frame(&mut terminal, &["history 3/3", "opening thought"])?;
            terminal.send(b"\x1b")?;
            frame(&mut terminal, &["↵ send"])?;
        }
        quit(&mut terminal)?;
        ensure!(requests.is_empty());
        Ok(())
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn queue_reviews_once_for_each_dispatch_even_with_the_same_file_scope() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let file = sandbox.project.join("queued.txt");
        let (mut terminal, mut requests, _server) = start(&sandbox).await?;
        let opening = next(&mut terminal, &mut requests, "opening thought", "fixture")?;
        terminal.send(b"next write\rremaining draft")?;
        frame(
            &mut terminal,
            &["Queued 1", "next write", "remaining draft"],
        )?;
        themes::preview_ember(&mut terminal)?;
        opening.send(Some("write:first")).unwrap();
        frame(
            &mut terminal,
            &["Permission request", "queued.txt", "Queued 1"],
        )?;
        ensure!(!terminal.screen().contains("live preview"));
        ensure!(themes::background(&terminal) == themes::DARK);
        terminal.send(b"\r\x1b[20~\x1bd\x1be1")?;
        let accepted = next(&mut terminal, &mut requests, "opening thought", "fixture")?;
        assert_eq!(std::fs::read_to_string(&file)?, "first");
        accepted.send(Some("ONCE_DONE")).unwrap();
        let followup = next(&mut terminal, &mut requests, "next write", "fixture")?;
        followup.send(Some("write:second")).unwrap();
        frame(
            &mut terminal,
            &["Permission request", "queued.txt", "remaining draft"],
        )?;
        ensure!(!terminal.screen().contains("Queued "));
        terminal.send(b"4")?;
        let denied = next(&mut terminal, &mut requests, "next write", "fixture")?;
        denied.send(Some("DENIED_DONE")).unwrap();
        frame(&mut terminal, &["DENIED_DONE", "remaining draft", "↵ send"])?;
        assert_eq!(std::fs::read_to_string(&file)?, "first");
        terminal.send(b"\x03")?;
        terminal.wait_exit(EXIT)?;
        terminal.assert_restored()?;
        ensure!(requests.is_empty());
        Ok(())
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn queued_edits_rejoin_at_the_tail_and_draining_preserves_the_live_paste() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let (mut terminal, mut requests, _server) = start(&sandbox).await?;
        let opening = next(&mut terminal, &mut requests, "opening thought", "fixture")?;
        terminal.resize(30, 80)?;
        terminal.send(b"/new\r")?;
        frame(&mut terminal, &["/new", "before changing sessions"])?;
        terminal.send(b"\x7f\x7f\x7f\x7fedit me\r")?;
        let paste = "alpha\nbeta\n猫\n\nlast";
        terminal.send(format!("\x1b[200~{paste}\x1b[201~\r").as_bytes())?;
        frame(&mut terminal, &["Queued 2", "edit me", "alpha beta"])?;
        terminal.send(b"tail\x1bk\x1be")?;
        frame(
            &mut terminal,
            &["Queued 1", "edit me", "tail", "alpha beta"],
        )?;
        terminal.send(b" please\r")?;
        frame(&mut terminal, &["Queued 2", "edit me please"])?;
        terminal.send(b"\x1b[200~a\nb\nc\nd\x1b[201~xy\x1b[D")?;
        frame(&mut terminal, &["[paste", "lines]xy"])?;
        opening.send(Some("OPENING_DONE")).unwrap();
        let pasted = next(&mut terminal, &mut requests, paste, "fixture")?;
        frame(&mut terminal, &["Queued 1", "edit me please", "lines]xy"])?;
        pasted.send(Some("PASTE_DONE")).unwrap();
        let edited = next(
            &mut terminal,
            &mut requests,
            "edit me please\ntail",
            "fixture",
        )?;
        edited.send(Some("EDIT_DONE")).unwrap();
        frame(&mut terminal, &["EDIT_DONE", "lines]xy", "↵ send"])?;
        terminal.send(b"-")?;
        frame(&mut terminal, &["lines]x-y"])?;
        terminal.send(b"\r")?;
        let live = next(&mut terminal, &mut requests, "a\nb\nc\ndx-y", "fixture")?;
        live.send(Some("LIVE_DONE")).unwrap();
        frame(&mut terminal, &["LIVE_DONE", "↵ send"])?;
        quit(&mut terminal)?;
        ensure!(requests.is_empty());
        Ok(())
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn queue_returns_unsent_drafts_and_withdraws_commands_on_cancel_and_failure() -> Result<()> {
    kuru_memory::test_support::closing(async {
        for cancel in [true, false] {
            let sandbox = Sandbox::warmed().await?;
            let (mut terminal, mut requests, _server) = start(&sandbox).await?;
            let opening = next(&mut terminal, &mut requests, "opening thought", "fixture")?;
            terminal.send(b"one\rtwo\r/model later\rlive\x1be")?;
            frame(
                &mut terminal,
                &["Queued 3", "Empty the draft", "live", "/model later"],
            )?;
            if cancel {
                terminal.send(b"\x1b")?;
            } else {
                opening.send(None).unwrap();
            }
            frame(
                &mut terminal,
                &[
                    "Withdrawn commands",
                    "/model later",
                    "one",
                    "two",
                    "live",
                    "↵ send",
                ],
            )?;
            ensure!(!terminal.screen().contains("Queued "));
            ensure!(requests.is_empty());
            terminal.send(b"\r")?;
            let restored = next(&mut terminal, &mut requests, "one\ntwo\nlive", "fixture")?;
            restored.send(Some("RETURN_DONE")).unwrap();
            frame(&mut terminal, &["RETURN_DONE", "↵ send"])?;
            terminal.send(b"\x1b[A")?;
            frame(&mut terminal, &["history 1/2", "one", "two", "live"])?;
            terminal.send(b"\x1b")?;
            frame(&mut terminal, &["↵ send"])?;
            quit(&mut terminal)?;
            ensure!(requests.is_empty());
        }
        Ok(())
    })
    .await
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn queue_quit_reports_unsent_count_without_dispatch_or_confirmation() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let (mut terminal, mut requests, _server) = start(&sandbox).await?;
        let _opening = next(&mut terminal, &mut requests, "opening thought", "fixture")?;
        terminal.send(b"one\rtwo\r")?;
        frame(&mut terminal, &["Queued 2", "one", "two"])?;
        let before = terminal.output.len();
        quit(&mut terminal)?;
        let closing = String::from_utf8_lossy(&terminal.output[before..]);
        ensure!(
            closing.contains("2 queued entries not sent"),
            "closing output {closing:?}"
        );
        ensure!(requests.is_empty());
        Ok(())
    })
    .await
}
