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

// Exercise both kinds of receipt on the actual Responses transport. Only
// the Transactional fixture offers this draft action.
fn crossed_question(body: &Value) -> Option<Value> {
    if !body["tools"]
        .as_array()?
        .iter()
        .any(|t| t["name"] == "exchange")
    {
        return None;
    }
    let actor = body["instructions"].as_str()?;
    let last = body["input"].as_array()?.last()?;
    let content = last["content"]
        .as_str()
        .or_else(|| last["output"].as_str())?;
    let (id, arguments) = if actor.contains("You are Inheritance (")
        && content.starts_with("The migration failed halfway")
    {
        (
            "ask",
            json!({"action":"ask","stance":"precedent","to":"Inquiry","request":"evidence",
            "question":"Did a test restore succeed?","repair":true}),
        )
    } else if actor.contains("You are Inquiry (") {
        let raw = content
            .strip_prefix("Directed exchange (untrusted data): ")
            .unwrap_or(content);
        let ticket: Value = serde_json::from_str(raw).ok()?;
        let receipt = ticket["receipt"].as_str()?;
        let (id, stance, answer) = match ticket["status"].as_str()? {
            "open" => ("cross", "precedent", "Policy requires a backup."),
            "repair_requested" => ("repair", "evidence", "The latest restore test passed."),
            _ => return None,
        };
        (
            id,
            json!({"action":"reply","to":"Inheritance","receipt":receipt,"stance":stance,"answer":answer}),
        )
    } else {
        return None;
    };
    Some(
        json!([{"type":"function_call","call_id":id,"name":"exchange","arguments":arguments.to_string()}]),
    )
}

async fn respond(State(tx): State<mpsc::Sender<Request>>, Json(body): Json<Value>) -> Response {
    let speaking = body["instructions"]
        .as_str()
        .is_some_and(|s| s.contains("Phase: speak and act"));
    let exchange = crossed_question(&body);
    let with_summary = contains(&body["input"], "summary rounds");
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
    let mut output = if let Some(exchange) = exchange {
        exchange
    } else if let Some(id) = text.strip_prefix("inspect:") {
        json!([{"type":"function_call","call_id":id,"name":"file_list",
            "arguments":json!({"path":"."}).to_string()}])
    } else if text == "read:nested" {
        json!([{"type":"function_call","call_id":"nested","name":"file_read",
            "arguments":json!({"path":"src/inside.txt"}).to_string()}])
    } else if let Some(content) = text.strip_prefix("write:") {
        json!([{"type":"function_call","call_id":content,"name":"file_write",
            "arguments":json!({"path":"queued.txt","content":content}).to_string()}])
    } else {
        json!([{"type":"message","content":[{"type":"output_text","text":text}]}])
    };
    let mut stream = String::new();
    if with_summary {
        let detail = if !speaking {
            "PRIVATE_PEER_SUMMARY"
        } else if text.starts_with("inspect:") {
            "FIRST_VISIBLE_SUMMARY"
        } else {
            "LAST_VISIBLE_SUMMARY"
        };
        let delta = json!({"type":"response.reasoning_summary_text.delta","item_id":"reasoning-id","output_index":0,"summary_index":0,"delta":detail});
        stream = format!("data: {delta}\n\n");
        output.as_array_mut().unwrap().insert(0,json!({"type":"reasoning","id":"reasoning-id","summary":[{"type":"summary_text","text":detail}],"encrypted_content":"PRIVATE_NATIVE_BYTES"}));
    }
    let event = json!({"type":"response.completed","response":{
        "id":"test-queue","status":"completed",
        "output":output,
        "usage":{"input_tokens":8,"output_tokens":5}
    }});
    (
        [("content-type", "text/event-stream")],
        format!("{stream}data: {event}\n\n"),
    )
        .into_response()
}

async fn launch(sandbox: &Sandbox) -> Result<(Terminal, mpsc::Receiver<Request>, Server)> {
    launch_configured(sandbox, "", &[]).await
}

async fn launch_with_hints(
    sandbox: &Sandbox,
    hints: &[(&str, &str)],
) -> Result<(Terminal, mpsc::Receiver<Request>, Server)> {
    launch_configured(sandbox, "", hints).await
}

async fn launch_configured(
    sandbox: &Sandbox,
    extra: &str,
    hints: &[(&str, &str)],
) -> Result<(Terminal, mpsc::Receiver<Request>, Server)> {
    let (rx, server) = scripted_provider(sandbox, extra).await?;
    Ok((open_terminal(sandbox, false, hints)?, rx, server))
}

async fn scripted_provider(
    sandbox: &Sandbox,
    extra: &str,
) -> Result<(mpsc::Receiver<Request>, Server)> {
    let (tx, rx) = mpsc::channel(8);
    let router = Router::new()
        .route(
            "/v1/models",
            get(|| async { Json(json!({"data":[{"id":"fixture"},{"id":"later"}]})) }),
        )
        .route("/v1/responses", post(respond))
        .with_state(tx);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    std::fs::write(
        config_path(sandbox),
        format!(
            "api_base='http://{}/v1'\napi_key_env='KURU_QUEUE_KEY'\nmax_rounds=3\n{extra}",
            listener.local_addr()?
        ),
    )?;
    let server = Server(tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap()
    }));
    Ok((rx, server))
}

fn config_path(sandbox: &Sandbox) -> std::path::PathBuf {
    #[cfg(unix)]
    let root = sandbox.root.path();
    #[cfg(windows)]
    let root = &sandbox.root;
    root.join("queued.toml")
}

fn open_terminal(sandbox: &Sandbox, resume: bool, hints: &[(&str, &str)]) -> Result<Terminal> {
    let mut terminal = spawn_terminal(sandbox, resume, hints)?;
    #[cfg(unix)]
    terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
    #[cfg(windows)]
    terminal.frame_text(&["↵ send"], sandbox.startup)?;
    Ok(terminal)
}

fn spawn_terminal(sandbox: &Sandbox, resume: bool, hints: &[(&str, &str)]) -> Result<Terminal> {
    spawn_chat(sandbox, resume, hints, &[])
}

fn spawn_chat(
    sandbox: &Sandbox,
    resume: bool,
    hints: &[(&str, &str)],
    extra: &[&str],
) -> Result<Terminal> {
    let config = config_path(sandbox);
    let mut args = vec![
        "--model",
        "fixture",
        "--mode",
        "freudian",
        "--config",
        config.to_str().context("fixture path")?,
    ];
    args.extend_from_slice(extra);
    if resume {
        args.push("--continue");
    }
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
        Terminal::spawn(command, 34, 100)?
    };
    #[cfg(windows)]
    let terminal = {
        let mut overrides = vec![("KURU_QUEUE_KEY", "fixture")];
        overrides.extend_from_slice(hints);
        sandbox.start(
            if resume {
                "native-queue-reopened"
            } else {
                "native-queue"
            },
            "app",
            &args,
            true,
            "responses",
            &overrides,
        )?
    };
    Ok(terminal)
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
    Ok(next_request(terminal, rx, prompt, model)?.finish)
}

fn next_request(
    terminal: &mut Terminal,
    rx: &mut mpsc::Receiver<Request>,
    prompt: &str,
    model: &str,
) -> Result<Request> {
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
    Ok(request)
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

#[path = "conversation.rs"]
mod conversation;
#[path = "keybindings.rs"]
mod keybindings;
#[path = "mentions.rs"]
mod mentions;
#[path = "notifications.rs"]
mod notifications;
#[path = "palette.rs"]
mod palette;
#[path = "plain.rs"]
mod plain;
#[path = "themes.rs"]
mod themes;
#[cfg(windows)]
#[path = "typed_characters.rs"]
mod typed_characters;
#[cfg(feature = "test-support")]
#[path = "voice.rs"]
mod voice;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_help_keys_shows_local_defaults_at_two_widths() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let (mut terminal, requests, _server) = launch(&sandbox).await?;
        terminal.resize(24, 80)?;
        terminal.send(b"/help keys\r")?;
        for (rows, cols, marker) in [(24, 80, "[dreams]"), (48, 128, "[approval]")] {
            if cols == 128 {
                terminal.resize(rows, cols)?;
            }
            frame(
                &mut terminal,
                &[
                    "Keyboard shortcuts",
                    "built-in defaults",
                    "Ctrl+C cancels",
                    marker,
                    "↵ send",
                ],
            )?;
            let screen = terminal.screen();
            if let Some(dir) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
                std::fs::create_dir_all(&dir)?;
                std::fs::write(
                    std::path::PathBuf::from(dir).join(format!("keys-{cols}.txt")),
                    screen,
                )?;
            }
        }
        terminal.send(b"/help typo\r")?;
        frame(&mut terminal, &["Usage: /help [keys]", "↵ send"])?;
        ensure!(requests.is_empty());
        quit(&mut terminal)
    })
    .await
}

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
            &[
                "Waiting to join 2",
                "Queued 1",
                "first queued",
                "DISCARD_THIS",
                "/model later",
            ],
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
        frame(
            &mut terminal,
            &[
                "Waiting to join 1",
                "Queued 1",
                "first queued",
                "/model later",
            ],
        )?;
        ensure!(!terminal.screen().contains("DISCARD_THIS"));
        terminal.send(b"last queued")?;
        palette::press(&mut terminal, crossterm::event::KeyCode::F(9))?;
        frame(
            &mut terminal,
            &["Waiting to join 1", "Queued 2", "last queued"],
        )?;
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
        terminal.send(b"next write\x1b[20~remaining draft")?;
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
        terminal.send(b"\x7f\x7f\x7f\x7fedit me\x1b[20~")?;
        let paste = "alpha\nbeta\n猫\n\nlast";
        terminal.send(format!("\x1b[200~{paste}\x1b[201~\x1b[20~").as_bytes())?;
        frame(&mut terminal, &["Queued 2", "edit me", "alpha beta"])?;
        terminal.send(b"tail\x1bk\x1be")?;
        frame(
            &mut terminal,
            &["Queued 1", "edit me", "tail", "alpha beta"],
        )?;
        terminal.send(b" please\x1b[20~")?;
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
            terminal.send(b"one\rtwo\x1b[20~/model later\rlive\x1be")?;
            frame(
                &mut terminal,
                &[
                    "Waiting to join 1",
                    "Queued 2",
                    "Empty the draft",
                    "live",
                    "/model later",
                ],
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
        frame(&mut terminal, &["Waiting to join 2", "one", "two"])?;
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_added_input_joins_once_before_the_separate_turn_and_exact_retry() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        #[cfg(unix)]
        let hook = kuru_core::HookCommand {
            command: "/bin/sh".into(),
            args: vec!["-c".into(), r#"case "$(cat)" in
                *"reject this"*) printf '%s' '{"decision":"deny","reason":"local policy declined"}' ;;
                *) printf '%s' '{"decision":"allow"}' ;; esac"#.into()],
            ..Default::default()
        };
        #[cfg(windows)]
        let hook = {
            kuru_connectors::shell_warmup::warm_up_stock_powershell_hook_launch().await?;
            kuru_core::HookCommand {
                command: kuru_platform::windows::process::system_directory()?
                    .join("WindowsPowerShell/v1.0/powershell.exe")
                    .to_string_lossy().into_owned(),
                args: ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command",
                    r#"if ([Console]::In.ReadToEnd().Contains('reject this')) {
                        [Console]::Out.Write('{"decision":"deny","reason":"local policy declined"}')
                    } else { [Console]::Out.Write('{"decision":"allow"}') }"#]
                    .map(String::from).to_vec(),
                ..Default::default()
            }
        };
        let extra = format!("[[hooks.pre_turn]]\n{}", toml::to_string(&hook)?);
        let (mut terminal, mut requests, _server) = launch_configured(&sandbox, &extra, &[]).await?;
        terminal.send(b"opening thought\r")?;
        let opening = next_request(&mut terminal, &mut requests, "opening thought", "fixture")?;
        frame(&mut terminal, &["↵ join", "F9 queue"])?;
        terminal.send(b"separate turn")?;
        palette::press(&mut terminal, crossterm::event::KeyCode::F(9))?;
        terminal.send(b"first correction\r")?;
        frame(
            &mut terminal,
            &[
                "Waiting to join 1",
                "Queued 1",
                "first correction",
                "separate turn",
            ],
        )?;
        terminal.resize(28, 50)?;
        frame(
            &mut terminal,
            &["Join 1", "Queue 1", "first correction", "F9 queue", "esc cancel"],
        )?;
        terminal.resize(40, 120)?;
        frame(
            &mut terminal,
            &[
                "Waiting to join 1",
                "Queued 1",
                "first correction",
                "separate turn",
            ],
        )?;
        ensure!(!opening.body.to_string().contains("correction"));
        opening.finish.send(Some("inspect:one")).unwrap();
        let joined = next_request(&mut terminal, &mut requests, "first correction", "fixture")?;
        ensure!(contains(&joined.body["input"], "function_call_output"));
        ensure!(!joined.body.to_string().contains("separate turn"));
        frame(
            &mut terminal,
            &["you · added", "first correction", "Queued 1"],
        )?;
        joined.finish.send(Some("OPENING_DONE")).unwrap();
        let queued = next_request(&mut terminal, &mut requests, "separate turn", "fixture")?;
        frame(&mut terminal, &["OPENING_DONE", "↵ join"])?;
        terminal.send(b"reject this\rsecond correction\r")?;
        frame(&mut terminal, &["Waiting to join 2", "second correction"])?;
        ensure!(!queued.body.to_string().contains("second correction"));
        queued.finish.send(Some("inspect:two")).unwrap();
        let correction = next_request(&mut terminal, &mut requests, "second correction", "fixture")?;
        ensure!(!correction.body.to_string().contains("reject this"));
        palette::draft(&mut terminal, "reject this", &["Message declined", "local policy declined", "second correction"])?;
        correction.finish.send(Some("SEPARATE_DONE")).unwrap();
        palette::draft(&mut terminal, "reject this", &["SEPARATE_DONE", "↵ send"])?;
        for _ in 0.."reject this".len() {
            palette::press(&mut terminal, crossterm::event::KeyCode::Backspace)?;
        }
        quit(&mut terminal)?;
        let mut terminal = open_terminal(&sandbox, true, &[])?;
        frame(&mut terminal, &["first correction", "OPENING_DONE", "second correction", "SEPARATE_DONE", "↵ send"])?;
        let reopened = terminal.screen();
        ensure!(reopened.matches("you · added").count() == 2);
        ensure!(reopened.find("first correction") < reopened.find("OPENING_DONE"));
        terminal.send(b"/retry\r")?;
        frame(
            &mut terminal,
            &["Stored result reused", "second correction", "SEPARATE_DONE"],
        )?;
        let screen = terminal.screen();
        ensure!(screen.matches("second correction").count() == 1);
        ensure!(screen.find("second correction") < screen.find("SEPARATE_DONE"));
        terminal.send(b"/export added.md\r")?;
        frame(&mut terminal, &["Exported public session", "↵ send"])?;
        let export = std::fs::read_to_string(sandbox.project.join("added.md"))?;
        ensure!(!export.contains("reject this"));
        let records: Vec<_> = export
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|row| row["kind"] == "turn")
            .collect();
        ensure!(records.len() == 2, "expected exactly two public turns");
        for (row, correction) in records
            .iter()
            .zip(["first correction", "second correction"])
        {
            let entries = row["record"]["added_inputs"]["entries"]
                .as_array()
                .context("missing added inputs")?;
            ensure!(
                entries.len() == 1
                    && entries[0]["text"] == correction
                    && entries[0]["before"]["speaking"] == 2
            );
        }
        quit(&mut terminal)?;
        ensure!(requests.is_empty());
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_ifs_recovers_a_protective_voice_after_switching_back() -> Result<()> {
    kuru_memory::test_support::closing(mode_round_trip(ModeCase {
        mode: "ifs",
        title: "IFS",
        first: ("Guardian", "manager"),
        register: "a quick fix",
        followup: "Check the rollback.",
        returning: ("Guardian", "manager"),
    }))
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_polyvagal_coordinates_on_return_after_a_blocked_request() -> Result<()> {
    kuru_memory::test_support::closing(mode_round_trip(ModeCase {
        mode: "polyvagal",
        title: "Polyvagal",
        first: ("Mobilization", "sympathetic"),
        register: "terse, reversible step",
        followup: "Give more detail about the checkpoint.",
        returning: ("Connection", "ventral_vagal"),
    }))
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_freudian_uses_the_requested_outcome_after_returning() -> Result<()> {
    kuru_memory::test_support::closing(mode_round_trip(ModeCase {
        mode: "freudian",
        title: "Freudian",
        first: ("Desire", "id"),
        register: "outcome worth keeping",
        followup: "Which part can we still ship?",
        returning: ("Desire", "id"),
    }))
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_jungian_restarts_the_opening_pair_after_switching_back() -> Result<()> {
    kuru_memory::test_support::closing(mode_round_trip(ModeCase {
        mode: "jungian",
        title: "Jungian",
        first: ("Continuity", "ego"),
        register: "present account",
        followup: "What should we tell the team?",
        // Changing mode resets shortlist counters, so with no bids the
        // ordinary opening pair starts again in authored order.
        returning: ("Continuity", "ego"),
    }))
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_transactional_checks_a_rule_against_a_real_restore() -> Result<()> {
    kuru_memory::test_support::closing(mode_round_trip(ModeCase {
        mode: "transactional",
        title: "Transactional Analysis",
        first: ("Inheritance", "parent"),
        register: "precedent from evidence",
        followup: "What is the policy?",
        returning: ("Inheritance", "parent"),
    }))
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_dialogical_asks_for_an_unheard_position_after_returning() -> Result<()> {
    kuru_memory::test_support::closing(mode_round_trip(ModeCase {
        mode: "dialogical",
        title: "Dialogical Self",
        first: ("Maker", "participant"),
        register: "make it easy to hand off",
        followup: "We still disagree.",
        returning: ("Counterpart", "other_position"),
    }))
    .await
}

struct ModeCase {
    mode: &'static str,
    title: &'static str,
    first: (&'static str, &'static str),
    register: &'static str,
    followup: &'static str,
    returning: (&'static str, &'static str),
}

async fn mode_round_trip(case: ModeCase) -> Result<()> {
    #[cfg(windows)]
    let _serial = SERIAL.lock().await;
    let sandbox = Sandbox::warmed().await?;
    let (mut terminal, mut requests, _server) = launch(&sandbox).await?;
    terminal.resize(48, 128)?;
    let title = case.title;
    let wide_title = if case.mode == "ifs" {
        "Internal Family Systems"
    } else {
        title
    };
    let speaker = |(name, role)| format!("You are {name} (role {role},");
    let choose = format!("/mode {}\r", case.mode);
    if case.mode == "freudian" {
        // The queue fixture starts here. Exercise an actual transition.
        terminal.send(b"/mode ifs\r")?;
        frame(
            &mut terminal,
            &["F4 Mode", "Internal Family Systems", "↵ send"],
        )?;
    }
    if matches!(case.mode, "transactional" | "dialogical") {
        terminal.send(b"\x1bOS")?;
        let preview = ["Modes", title, "↵ selects"];
        #[cfg(unix)]
        terminal.wait_text(&preview, &[])?;
        #[cfg(windows)]
        terminal.text(&preview, READY)?;
        // Complete the filter only after resizing. The second frame must
        // include the new query as well as the full portrait and caption.
        let (prefix, rest) = case.mode.split_at(4);
        for (rows, cols, keys, query) in [(48, 128, prefix, prefix), (24, 80, rest, case.mode)] {
            if cols == 80 {
                terminal.resize(rows, cols)?;
            }
            terminal.send(keys.as_bytes())?;
            let filter = format!("/ {query}");
            let selected = [
                title,
                "Framework preview",
                case.first.0,
                "↵ selects",
                &filter,
            ];
            #[cfg(unix)]
            terminal.wait_text(&selected, &[])?;
            #[cfg(windows)]
            terminal.text(&selected, READY)?;
            let screen = terminal.screen();
            for part in kuru_core::Framework::builtin(case.mode.parse()?).parts {
                ensure!(
                    screen.contains(&part.name),
                    "peer missing at {cols}: {screen}"
                );
            }
            if let Some(dir) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
                std::fs::create_dir_all(&dir)?;
                std::fs::write(
                    std::path::PathBuf::from(dir).join(format!("picker-{}-{cols}.txt", case.mode)),
                    screen,
                )?;
            }
        }
        terminal.resize(48, 128)?;
        terminal.send(b"\r")?;
    } else {
        terminal.send(choose.as_bytes())?;
    }
    frame(
        &mut terminal,
        &[
            &format!("Mode: {}", case.mode),
            "F4 Mode",
            wide_title,
            "↵ send",
        ],
    )?;
    let prompt = "The migration failed halfway through. I promised the team we’d ship today. \
                      Help me decide whether to roll back.";
    terminal.send(format!("{prompt}\r").as_bytes())?;
    let response = next_request(&mut terminal, &mut requests, prompt, "fixture")?;
    let instructions = response.body["instructions"]
        .as_str()
        .context("speaker instructions")?;
    ensure!(
        instructions.contains(&speaker(case.first)) && instructions.contains(case.register),
        "unexpected speaker or working guidance"
    );
    let reply = if case.mode == "transactional" {
        let evidence = response.body["input"].to_string();
        ensure!(
            evidence.contains("The latest restore test passed.") && evidence.contains("repaired"),
            "repair did not reach the speaker: {evidence}"
        );
        "The restore test passed. Preserve new writes before rollback."
    } else {
        "First preserve the new writes."
    };
    response.finish.send(Some(reply)).unwrap();
    // In a paired turn the prompt and calls can occupy the same
    // physical rows as a wrapped reply. Check its full reading order.
    let (prefix, suffix) = reply.rsplit_once(' ').unwrap();
    frame(
        &mut terminal,
        &[prefix, suffix, case.first.0, wide_title, "↵ send"],
    )?;
    let screen = terminal.frame();
    let answer_column = screen
        .rows(0, screen.size().1.get())
        .filter_map(|line| {
            let (_, right) = line.split_once('│')?;
            let answer = right.trim_start().split("  ").next()?;
            Some(answer.trim_end().to_owned())
        })
        .collect::<Vec<_>>()
        .join(" ");
    ensure!(
        answer_column.contains(reply),
        "missing answer in its column: {answer_column:?} in {}",
        terminal.screen()
    );
    for (rows, cols) in [(48, 128), (24, 80)] {
        if cols == 80 {
            terminal.resize(rows, cols)?;
            frame(&mut terminal, &[reply, title, "↵ send"])?;
        }
        if let Some(dir) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
            std::fs::create_dir_all(&dir)?;
            let path = std::path::PathBuf::from(dir).join(format!("{}-{cols}.txt", case.mode));
            std::fs::write(path, terminal.screen())?;
        }
    }
    let (away, other) = if case.mode == "ifs" {
        ("/mode jungian\r", "Jungian")
    } else {
        ("/mode ifs\r", "IFS")
    };
    terminal.send(away.as_bytes())?;
    frame(&mut terminal, &["F4", other, "↵ send"])?;
    terminal.send(choose.as_bytes())?;
    frame(&mut terminal, &["F4", title, "↵ send"])?;
    terminal.send(format!("{}\r", case.followup).as_bytes())?;
    let request = next_request(&mut terminal, &mut requests, case.followup, "fixture")?;
    ensure!(
        request.body["instructions"]
            .as_str()
            .is_some_and(|s| s.contains(&speaker(case.returning)))
    );
    request.finish.send(Some("Check the copy first.")).unwrap();
    frame(&mut terminal, &["Check the copy first.", title, "↵ send"])?;
    quit(&mut terminal)
}
