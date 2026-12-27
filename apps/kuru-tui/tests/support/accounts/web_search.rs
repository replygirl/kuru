//! Drive hosted search and a separate ordinary turn over the actual subscription wire.
use super::*;

const QUERY: &str = "public toolkit guide";
const URL: &str = "https://guide.example.test/start";

pub(super) fn proposal(provider: &Provider, request: &Value) -> Option<Value> {
    if provider.search_call.load(SeqCst) == 0
        || request["input"][0]["role"] != "developer"
        || !request["input"][0]["content"]
            .as_array()?
            .iter()
            .any(|part| {
                part["text"]
                    .as_str()
                    .is_some_and(|text| text.contains("Phase: speak and act"))
            })
    {
        return None;
    }
    let id = provider.search_call.swap(0, SeqCst);
    assert!(
        request["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|tool| tool["type"] == "function" && tool["name"] == "web_search")
    );
    Some(
        json!({"type":"function_call","name":"web_search","call_id":format!("query-{id}"),
        "arguments":json!({"query":QUERY}).to_string()}),
    )
}

pub(super) fn hosted(request: &Value) -> Option<Response> {
    if request["tools"][0]["type"] != "web_search" {
        return None;
    }
    let evidence = json!({"type":"response.completed","response":{"id":"search-response","status":"completed",
        "output":[
        {"type":"web_search_call","id":"ws","status":"completed","action":{"type":"search"}},
        {"type":"message","role":"assistant","status":"completed","content":[
            {"type":"output_text","text":"Returned result","annotations":[
                {"type":"url_citation","url":URL,"title":"Toolkit guide"}]}
        ]}],"usage":{"input_tokens":31,"output_tokens":9}}});
    Some(
        (
            [(CONTENT_TYPE, "text/event-stream")],
            format!("data: {evidence}\n\n"),
        )
            .into_response(),
    )
}

fn searches(provider: &Provider) -> Result<usize> {
    let mut count = 0;
    for (account, body) in provider.requests.lock().unwrap().iter() {
        ensure!(account == FIRST);
        let request: Value = serde_json::from_str(body)?;
        if request["tools"][0]["type"] == "web_search" {
            ensure!(request["tools"] == json!([{"type":"web_search"}]));
            ensure!(
                request["input"]
                    == json!([{"role":"user","content":[{"type":"input_text","text":QUERY}]}])
            );
            ensure!(!body.contains("PRIVATE_CONTEXT") && !body.contains("Phase:"));
            count += 1;
        }
    }
    Ok(count)
}

fn exercise(issuer: &Issuer, sandbox: &Sandbox) -> Result<()> {
    ensure!(
        issuer
            .cli(sandbox, &["login", "--device"])?
            .status
            .success()
    );
    let mut terminal = issuer.terminal(
        sandbox,
        "search",
        "codex",
        &["-c", "max_tool_calls=1"],
        &["↵ send", "future-model"],
    )?;
    issuer.provider.search_call.store(1, SeqCst);
    terminal.send(b"PRIVATE_CONTEXT find the manual\r")?;
    frame(
        &mut terminal,
        &[
            "Permission request",
            "ChatGPT web search",
            QUERY,
            "1 once",
            "4 deny",
        ],
        "",
    )?;
    ensure!(
        searches(&issuer.provider)? == 0,
        "query sent before approval"
    );
    terminal.send(b"1")?;
    frame(
        &mut terminal,
        &["web_search", "Complete", "REPLY_ALPHA", "1 turn", "F6 next"],
        "",
    )?;
    ensure!(searches(&issuer.provider)? == 1);
    #[cfg(unix)]
    terminal.send(b"\x1b[17~\x1b[18~")?;
    #[cfg(windows)]
    {
        use crossterm::event::{KeyCode, KeyModifiers};
        terminal.committed_key(KeyCode::F(6), KeyModifiers::NONE)?;
        terminal.committed_key(KeyCode::F(7), KeyModifiers::NONE)?;
    }
    frame(
        &mut terminal,
        &[
            "web sources · untrusted",
            "Toolkit guide",
            URL,
            "Returned result",
        ],
        "",
    )?;
    issuer.provider.search_call.store(2, SeqCst);
    terminal.send(b"repeat please\r")?;
    frame(&mut terminal, &["Permission request", QUERY, "4 deny"], "")?;
    terminal.send(b"4")?;
    frame(
        &mut terminal,
        &["web_search", "Denied", "2 turns", "↵ send"],
        "",
    )?;
    close(terminal)?;
    ensure!(searches(&issuer.provider)? == 1, "one-time approval leaked");
    let calls = issuer.provider.calls();
    let config = sandbox
        .project
        .parent()
        .context("project root")?
        .join("search.toml");
    for (policy, expected) in [
        ("", "permission_required"),
        (
            "[[permissions]]\naction='deny'\nselector={kind='native',name='web_search'}",
            "permission_denied",
        ),
    ] {
        std::fs::write(&config, policy)?;
        let output = issuer.cli(
            sandbox,
            &[
                "--config",
                config.to_str().context("fixture path")?,
                "tool",
                "web_search",
                "--args",
                r#"{"query":"confidential query"}"#,
            ],
        )?;
        ensure!(output.status.code() == Some(3) && output.stdout.is_empty());
        let stderr = std::str::from_utf8(&output.stderr)?;
        ensure!(!stderr.contains("confidential query"));
        let refusal: Value =
            serde_json::from_str(stderr.lines().last().context("missing refusal")?)?;
        ensure!(refusal["tool"] == "web_search" && refusal["error"] == expected);
    }
    ensure!(issuer.provider.calls() == calls);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn web_search_checks_the_query_before_hosted_dispatch_and_shows_sources() -> Result<()> {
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
