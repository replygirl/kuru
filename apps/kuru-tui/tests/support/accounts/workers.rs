//! Launch an authored mode and cross the actual permission and provider boundaries.
use super::*;

const BRIEF: &str = "check the example";
const PRIVATE: &str = "PRIVATE_ROOT_DRAFT";
const ANSWER: &str = "PRIVATE_WORKER_ANSWER";

pub(super) fn reply(provider: &Provider, request: &Value) -> Option<Value> {
    if request["instructions"]
        .as_str()
        .is_some_and(|s| s.contains("You are a temporary worker."))
    {
        let text = if request["input"].to_string().contains("empty return") {
            " "
        } else {
            ANSWER
        };
        return Some(
            json!({"type":"message","id":"worker-answer","content":[{"type":"output_text","text":text}]}),
        );
    }
    if !provider.worker_call.load(SeqCst)
        || !request["tools"]
            .as_array()?
            .iter()
            .any(|tool| tool["name"] == "delegate")
        || !provider.worker_call.swap(false, SeqCst)
    {
        return None;
    }
    let brief = if request["input"].to_string().contains("test exhaustion") {
        "empty return"
    } else {
        BRIEF
    };
    Some(
        json!({"type":"function_call","call_id":"delegate-1","name":"delegate","arguments":json!({"brief":brief}).to_string()}),
    )
}

fn requests(provider: &Provider) -> Result<usize> {
    let mut count = 0;
    for (account, body) in provider.requests.lock().unwrap().iter() {
        ensure!(account == FIRST);
        if !body.contains("You are a temporary worker.") {
            continue;
        }
        let request: Value = serde_json::from_str(body)?;
        let brief = if count == 0 { BRIEF } else { "empty return" };
        ensure!(
            request["input"] == json!([{"role":"user","content":brief}]),
            "worker {count} did not receive only its brief: {}",
            request["input"]
        );
        ensure!(!body.contains(PRIVATE) && !body.contains("ask_user"));
        count += 1;
    }
    Ok(count)
}

fn exercise(issuer: &Issuer, sandbox: &Sandbox) -> Result<()> {
    let root = sandbox.project.parent().context("project root")?;
    let modes = root.join("config/kuru/modes");
    std::fs::create_dir_all(&modes)?;
    std::fs::write(
        modes.join("workshop.toml"),
        concat!(
            include_str!("../../../../kuru-docs/public/workshop.toml"),
            "\n\"work.order\" = {value='direct'}\n\"work.handoffs\" = {value='workers'}\n"
        ),
    )?;
    ensure!(
        issuer
            .cli(sandbox, &["login", "--device"])?
            .status
            .success()
    );
    let mut terminal = issuer.terminal(
        sandbox,
        "worker",
        "codex",
        &["-c", "max_tool_calls=1"],
        &["↵ send", "future-model"],
    )?;
    issuer.provider.worker_call.store(true, SeqCst);
    terminal.send(format!("{PRIVATE}\r").as_bytes())?;
    frame(
        &mut terminal,
        &[
            "Permission request",
            "delegate to a worker",
            BRIEF,
            "1 once",
        ],
        "",
    )?;
    ensure!(requests(&issuer.provider)? == 0);
    terminal.send(b"1")?;
    frame(
        &mut terminal,
        &["REPLY_ALPHA", "1 turn", "↵ send", "worker 1"],
        "",
    )?;
    close(terminal)?;
    ensure!(requests(&issuer.provider)? == 1);
    ensure!(
        issuer
            .provider
            .requests
            .lock()
            .unwrap()
            .iter()
            .any(|(_, sent)| sent.contains(ANSWER))
    );

    issuer.provider.worker_call.store(true, SeqCst);
    let denied = issuer.cli(
        sandbox,
        &[
            "-c",
            "max_tool_calls=1",
            "run",
            "--output-format",
            "stream-json",
            PRIVATE,
        ],
    )?;
    ensure!(
        denied.status.success(),
        "{}",
        String::from_utf8_lossy(&denied.stderr)
    );
    let public = std::str::from_utf8(&denied.stdout)?;
    let end: Value =
        serde_json::from_str(public.lines().last().context("missing terminal record")?)?;
    ensure!(
        end["detail"]["worker_refusals"] == json!({"permission_required":1,"denied":0}),
        "{end}"
    );
    ensure!(!public.contains(BRIEF) && !public.contains(ANSWER));
    ensure!(requests(&issuer.provider)? == 1);
    let config = root.join("worker.toml");
    std::fs::write(
        &config,
        "[[permissions]]\naction='allow'\nselector={kind='native',name='delegate'}",
    )?;
    issuer.provider.worker_call.store(true, SeqCst);
    let limited = issuer.cli(
        sandbox,
        &[
            "--config",
            config.to_str().context("fixture path")?,
            "-c",
            "max_tool_calls=1",
            "run",
            "--json",
            "test exhaustion",
        ],
    )?;
    ensure!(
        limited.status.success(),
        "{}",
        String::from_utf8_lossy(&limited.stderr)
    );
    let value: Value = serde_json::from_slice(&limited.stdout)?;
    ensure!(
        value["limited"] == true && value["limit_reasons"] == json!(["worker-requests"]),
        "{value}"
    );
    ensure!(requests(&issuer.provider)? == 9);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn worker_review_checks_the_brief_and_headless_runs_keep_their_limits() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let mut issuer = Issuer::start().await?;
        issuer.mode = "@workshop";
        let result = exercise(&issuer, &sandbox);
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}
