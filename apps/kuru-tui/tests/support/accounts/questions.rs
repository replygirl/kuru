//! The real CLI and interactive driver share the same loopback provider.
use super::*;
#[cfg(windows)]
use crossterm::event::{KeyCode, KeyModifiers};

const PRIVATE: &str = "UNPUBLISHED_PLANNING";
const ANSWER: &str = "Include revisions";

pub(super) fn request(provider: &Provider, request: &Value) -> Option<Value> {
    let index = provider.question_call.load(SeqCst);
    if index == 0 {
        return None;
    }
    let instructions = request["instructions"]
        .as_str()
        .expect("Responses instructions missing");
    if instructions.contains("Phase: deliberate") {
        return Some(
            json!({"type":"message","id":"draft","content":[{"type":"output_text","text":PRIVATE}]}),
        );
    }
    assert!(instructions.contains("Phase: speak and act"));
    assert!(
        request["tools"]
            .as_array()
            .expect("missing active tools")
            .iter()
            .any(|tool| tool["name"] == "ask_user")
    );
    provider.question_call.store(0, SeqCst);
    Some(
        json!({"type":"function_call","call_id":format!("ask-{index}"),"name":"ask_user",
        "arguments":json!({"question":format!("Choose topic {index}?")}).to_string()}),
    )
}

fn expect_reply(provider: &Provider, index: usize, expected: Value) -> Result<()> {
    let mut sent = vec![];
    for (_, body) in provider.requests.lock().unwrap().iter().rev() {
        let request: Value = serde_json::from_str(body)?;
        for item in request["input"]
            .as_array()
            .context("missing provider input")?
        {
            if item["type"] == "function_call_output" && item["call_id"] == format!("ask-{index}") {
                let value: Value = serde_json::from_str(
                    item["output"]
                        .as_str()
                        .context("question output not text")?,
                )?;
                sent.push(value);
            }
        }
    }
    ensure!(
        sent == [expected],
        "unexpected answer for {index}: {sent:?}"
    );
    Ok(())
}

// ConPTY puts its visible cursor in this panel's answer field, away
// from the ordinary prompt placeholder required by frame_text.
fn question_frame(terminal: &mut Terminal, present: &[&str], answer: &str) -> Result<()> {
    #[cfg(unix)]
    return frame(terminal, present, answer);
    #[cfg(windows)]
    terminal.wait(
        "completed public question with its answer cursor",
        READY,
        |terminal| {
            let screen = terminal.frame();
            let (row, column) = screen.cursor_position();
            if row == 0 || screen.hide_cursor() {
                return false;
            }
            let label = screen
                .rows(0, screen.size().1.get())
                .nth(usize::from(row - 1))
                .unwrap_or_default();
            let entry = screen
                .rows(0, column)
                .nth(usize::from(row))
                .unwrap_or_default();
            let visible = terminal.screen();
            label.contains("Your answer")
                && present.iter().all(|needle| visible.contains(needle))
                && entry.ends_with(answer)
        },
    )
}

fn ask(issuer: &Issuer, terminal: &mut Terminal, index: usize) -> Result<()> {
    issuer.provider.question_call.store(index, SeqCst);
    terminal.send(format!("Need a choice {index}\r").as_bytes())?;
    question_frame(
        terminal,
        &[
            "Public question",
            "Part ·",
            &format!("Choose topic {index}?"),
            "public transcript",
            "F9 send",
            "Esc dismiss",
        ],
        "",
    )?;
    ensure!(!terminal.screen().contains(PRIVATE));
    Ok(())
}

fn exercise(issuer: &Issuer, sandbox: &Sandbox) -> Result<()> {
    let config = sandbox
        .project
        .parent()
        .context("project root")?
        .join("questions.toml");
    let policy = |action: &str| {
        std::fs::write(
            &config,
            format!(
                "api_base='http://{}/v1'\napi_key_env='KURU_PROJECT_API_KEY'\n[[permissions]]\naction='{action}'\nselector={{kind='native', name='ask_user'}}\n",
                issuer.address
            ),
        )
    };
    policy("ask")?;
    let base = [
        "--model",
        "fixture",
        "--config",
        config.to_str().context("fixture path")?,
    ];
    let mut terminal =
        issuer.terminal(sandbox, "public-answer", "responses", &base, &["↵ send"])?;
    ask(issuer, &mut terminal, 1)?;
    #[cfg(unix)]
    terminal.send(ANSWER.as_bytes())?;
    #[cfg(windows)]
    terminal.committed_text(ANSWER)?;
    question_frame(&mut terminal, &["F9 send"], ANSWER)?;
    #[cfg(unix)]
    terminal.send(b"\x1b[20~")?;
    #[cfg(windows)]
    terminal.committed_key(KeyCode::F(9), KeyModifiers::NONE)?;
    frame(
        &mut terminal,
        &[
            "ask_user",
            "REPLY_API",
            "1 turn",
            "you · answer",
            ANSWER,
            "↵ send",
        ],
        "",
    )?;
    expect_reply(
        &issuer.provider,
        1,
        json!({"status":"answered","answer":ANSWER}),
    )?;
    ask(issuer, &mut terminal, 2)?;
    #[cfg(unix)]
    terminal.send(b"\x1b")?;
    #[cfg(windows)]
    terminal.committed_key(KeyCode::Esc, KeyModifiers::NONE)?;
    frame(
        &mut terminal,
        &["2 turns", "Choose topic 2?", "[Dismissed]", "↵ send"],
        "",
    )?;
    expect_reply(&issuer.provider, 2, json!({"status":"dismissed"}))?;
    close(terminal)?;

    let resume = [&base[..], &["--continue"]].concat();
    let mut terminal = issuer.terminal(
        sandbox,
        "reopened-questions",
        "responses",
        &resume,
        &[
            "asks",
            "Choose topic 1?",
            ANSWER,
            "Choose topic 2?",
            "[Dismissed]",
            "↵ send",
        ],
    )?;
    ensure!(!terminal.screen().contains(PRIVATE));
    ask(issuer, &mut terminal, 3)?;
    #[cfg(unix)]
    terminal.send(b"\x03")?;
    #[cfg(windows)]
    terminal.committed_key(KeyCode::Char('c'), KeyModifiers::CONTROL)?;
    frame(&mut terminal, &["Cancelled", "↵ send"], "")?;
    ensure!(!terminal.screen().contains("Public question"));
    close(terminal)?;

    issuer.provider.question_call.store(4, SeqCst);
    let run = [
        "run",
        "A headless question",
        "--turn-id",
        "headless-ask",
        "--json",
    ];
    let output = issuer.cli_for(sandbox, "responses", &[&base[..], &run].concat())?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let first: Value = serde_json::from_slice(&output.stdout)?;
    expect_reply(&issuer.provider, 4, json!({"status":"unavailable"}))?;
    ensure!(!String::from_utf8_lossy(&output.stdout).contains(PRIVATE));
    let id = first["session"]
        .as_str()
        .context("missing question session")?;
    let calls = issuer.provider.calls();
    let retry = issuer.cli_for(
        sandbox,
        "responses",
        &[&base[..], &["--resume", id], &run].concat(),
    )?;
    ensure!(
        retry.status.success()
            && serde_json::from_slice::<Value>(&retry.stdout)? == first
            && issuer.provider.calls() == calls
    );
    let direct = [
        &base[..],
        &["tool", "ask_user", "--args", r#"{"question":"Choose?"}"#],
    ]
    .concat();
    let unavailable = issuer.cli_for(sandbox, "responses", &direct)?;
    ensure!(
        unavailable.status.success()
            && serde_json::from_slice::<Value>(&unavailable.stdout)?
                == json!({"status":"unavailable"})
    );
    policy("deny")?;
    let denied = issuer.cli_for(sandbox, "responses", &direct)?;
    ensure!(denied.status.code() == Some(3) && denied.stdout.is_empty());
    let error: Value = serde_json::from_str(
        std::str::from_utf8(&denied.stderr)?
            .lines()
            .last()
            .context("missing refusal")?,
    )?;
    ensure!(
        error["error"] == "permission_denied"
            && error["tool"] == "ask_user"
            && issuer.provider.calls() == calls
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn public_question_answers_dismissal_interrupt_and_headless_retry() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let issuer = Issuer::start().await?;
        let result = exercise(&issuer, &sandbox);
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}
