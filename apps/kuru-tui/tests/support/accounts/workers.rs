//! Launch an authored mode and cross the actual permission and provider boundaries.
use super::*;

const BRIEF: &str = "check the example";
const PRIVATE: &str = "PRIVATE_ROOT_DRAFT";
const ANSWER: &str = "PRIVATE_WORKER_ANSWER";

const FILE_BRIEF: &str = "inspect both files";
const FILE_ONLY: &str = "WORKER_EXCLUSIVE_CONTENT";
const TREE: &str = "outer worker brief";
const CHILD: &str = "a nested private check";
const PAST_LIMIT: &str = "should not start a third worker";

fn delegate(id: &str, brief: &str) -> Value {
    json!({"type":"function_call","call_id":id,"name":"delegate","arguments":json!({"brief":brief}).to_string()})
}

fn read(id: &str, path: &str) -> Value {
    json!({"type":"function_call","name":"file_read","call_id":id,
        "arguments":json!({"path":path}).to_string()})
}

pub(super) fn reply(provider: &Provider, request: &Value) -> Option<Value> {
    if request["instructions"]
        .as_str()
        .is_some_and(|s| s.contains("You are a temporary worker."))
    {
        let input = request["input"].as_array()?;
        let receipt = |id: &str| {
            input
                .iter()
                .any(|item| item["type"] == "function_call_output" && item["call_id"] == id)
        };
        if input.first()?["content"] == TREE && !receipt("child") {
            return Some(delegate("child", CHILD));
        }
        if input.first()?["content"] == CHILD && !receipt("leaf-limit") {
            // Refuse even an unsolicited request from a leaf.
            return Some(delegate("leaf-limit", PAST_LIMIT));
        }
        if !receipt("second-read") {
            if receipt("first-read") {
                return Some(read("second-read", "another.txt"));
            }
            if input.first()?["content"] == FILE_BRIEF {
                return Some(read("first-read", "shared.txt"));
            }
        }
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
    let input = request["input"].to_string();
    if input.contains("grant this part") && !input.contains("delegate both") {
        return Some(read("part-read", "shared.txt"));
    }
    let brief = if input.contains("delegate both") {
        FILE_BRIEF
    } else if input.contains("test exhaustion") {
        "empty return"
    } else if input.contains("test nested work") {
        TREE
    } else {
        BRIEF
    };
    Some(delegate("delegate-1", brief))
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

fn setup(issuer: &Issuer, sandbox: &Sandbox) -> Result<()> {
    let root = sandbox.project.parent().context("project root")?;
    let modes = root.join("config/kuru/modes");
    std::fs::create_dir_all(&modes)?;
    std::fs::write(
        modes.join("workshop.toml"),
        concat!(
            include_str!("../../../../kuru-docs/public/workshop.toml"),
            "\n\"work.order\" = {value='direct'}\n\"work.handoffs\" = {value='workers'}\n",
            "\"work.workers\" = {value={depth=2,fan_out=1}}\n"
        ),
    )?;
    ensure!(
        issuer
            .cli(sandbox, &["login", "--device"])?
            .status
            .success()
    );
    Ok(())
}

fn exercise(issuer: &Issuer, sandbox: &Sandbox) -> Result<()> {
    setup(issuer, sandbox)?;
    let root = sandbox.project.parent().context("project root")?;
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
    issuer.provider.worker_call.store(true, SeqCst);
    let tree = issuer.cli(
        sandbox,
        &[
            "--config",
            config.to_str().context("fixture path")?,
            "-c",
            "max_tool_calls=4",
            "-c",
            "max_parallel=1",
            "run",
            "--json",
            "test nested work",
        ],
    )?;
    ensure!(
        tree.status.success(),
        "{}",
        String::from_utf8_lossy(&tree.stderr)
    );
    let public = std::str::from_utf8(&tree.stdout)?;
    let value: Value = serde_json::from_str(public)?;
    ensure!(
        value["limited"] == true && value["limit_reasons"] == json!(["worker-depth"]),
        "{value}"
    );
    for hidden in [TREE, CHILD, PAST_LIMIT, ANSWER] {
        ensure!(!public.contains(hidden));
    }
    let mut nested = 0;
    for (_, request) in issuer.provider.requests.lock().unwrap().iter() {
        if request.contains("You are a temporary worker.") {
            let body: Value = serde_json::from_str(request)?;
            let brief = &body["input"][0]["content"];
            ensure!(brief != PAST_LIMIT);
            if brief == CHILD {
                nested += 1;
                ensure!(!request.contains(TREE));
                ensure!(
                    !body["tools"]
                        .as_array()
                        .is_some_and(|tools| tools.iter().any(|tool| tool["name"] == "delegate"))
                );
            }
        }
    }
    ensure!(
        nested == 2,
        "expected an initial leaf request and its refusal receipt"
    );
    inspect(
        issuer,
        sandbox,
        config.to_str().context("fixture path")?,
        value["session"].as_str().context("session missing")?,
    )
}

fn inspect(issuer: &Issuer, sandbox: &Sandbox, config: &str, session: &str) -> Result<()> {
    use super::super::inspection::panel;
    let invoke = |args: &[&str]| -> Result<String> {
        let output = issuer.cli(sandbox, args)?;
        ensure!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = String::from_utf8(output.stdout)?;
        for hidden in [TREE, CHILD, PAST_LIMIT, ANSWER] {
            ensure!(
                !text.contains(hidden) && !String::from_utf8_lossy(&output.stderr).contains(hidden)
            );
        }
        Ok(text)
    };
    let list = ["sessions", "workers", session];
    let metadata = invoke(&list)?;
    let rows: Vec<Value> = metadata
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    ensure!(rows.len() == 2);
    let index = rows
        .iter()
        .position(|row| row["origin"]["ordinal"] == 2)
        .context("nested worker missing")?;
    let child = &rows[index];
    ensure!(
        child["session_id"] == session
            && child["origin"]["part"] == "workshop.reader"
            && child["origin"]["parent"] == rows[1 - index]["id"]
    );
    let id = child["id"].as_str().context("child ID")?;
    let count = issuer.provider.calls();
    let mut terminal = issuer.terminal(
        sandbox,
        "worker-review",
        "codex",
        &["--config", config, "--resume", session],
        &["↵ send", "1 turn"],
    )?;
    terminal.send(b"/workers\r")?;
    panel(&mut terminal, &["Private workers", "Enter open", "1 of 2"])?;
    ensure!(!terminal.screen().contains(CHILD));
    if index == 1 {
        terminal.send(b"\x1b[B")?;
    }
    panel(
        &mut terminal,
        &["Worker 2 for workshop.reader", "Parent worker"],
    )?;
    terminal.send(b"\r")?;
    panel(
        &mut terminal,
        &[
            "Private worker transcript",
            CHILD,
            "Parent worker",
            "← workers",
        ],
    )?;
    ensure!(!terminal.screen().contains(TREE));
    terminal.send(b"\x1b[B")?;
    panel(
        &mut terminal,
        &["Tool · delegate", "leaf-limit", PAST_LIMIT],
    )?;
    terminal.send(b"\x1b[D")?;
    panel(
        &mut terminal,
        &["Private workers", "Enter open", "Parent worker"],
    )?;
    terminal.send(b"\x1b")?;
    frame(&mut terminal, &["↵ send", "1 turn"], "")?;
    ensure!(!terminal.screen().contains(CHILD) && !terminal.screen().contains(PAST_LIMIT));
    ensure!(issuer.provider.calls() == count);
    terminal.send(b"follow up\r")?;
    frame(&mut terminal, &["REPLY_ALPHA", "2 turns", "↵ send"], "")?;
    close(terminal)?;
    ensure!(issuer.provider.calls() > count);
    for (_, request) in &issuer.provider.requests.lock().unwrap()[count..] {
        ensure!(!request.contains(CHILD) && !request.contains(PAST_LIMIT));
    }

    let public = invoke(&["sessions", "export", session, "--format", "jsonl"])?;
    let manifest: Value = serde_json::from_str(public.lines().next().context("manifest missing")?)?;
    let node = manifest["head_node_id"]
        .as_str()
        .context("missing public head")?;
    invoke(&["sessions", "fork", session, node, "--child-id", "branch"])?;
    ensure!(invoke(&["sessions", "workers", "branch"])?.is_empty());
    invoke(&["sessions", "remove", session])?;
    ensure!(invoke(&list)? == metadata);

    let destination = sandbox.project.join("private.json");
    let export = |selected| {
        [
            "sessions",
            "worker-export",
            selected,
            id,
            "--output",
            "private.json",
        ]
    };
    let wrong = issuer.cli(sandbox, &export("branch"))?;
    ensure!(!wrong.status.success() && !destination.exists());
    ensure!(invoke(&export(session))?.is_empty());
    let saved: Value = serde_json::from_slice(&std::fs::read(&destination)?)?;
    ensure!(saved["info"] == *child && saved["brief"] == CHILD && saved["revision"].is_string());
    ensure!(
        saved["messages"].to_string().contains(PAST_LIMIT) && !saved.to_string().contains(TREE)
    );
    std::fs::write(&destination, "keep me")?;
    let occupied = issuer.cli(sandbox, &export(session))?;
    ensure!(!occupied.status.success() && std::fs::read_to_string(destination)? == "keep me");
    for result in [wrong, occupied] {
        ensure!(
            result.stdout.is_empty() && !String::from_utf8_lossy(&result.stderr).contains(CHILD)
        );
    }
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

fn files(issuer: &Issuer, sandbox: &Sandbox) -> Result<()> {
    setup(issuer, sandbox)?;
    let root = sandbox.project.parent().context("project root")?;
    let config = root.join("worker-files.toml");
    std::fs::write(
        &config,
        concat!(
            "max_tool_calls=3\n",
            "[[permissions]]\naction='allow'\nselector={kind='native',name='delegate'}\n",
            "[[permissions]]\naction='ask'\nselector={kind='native',name='file_read'}\n",
        ),
    )?;
    std::fs::write(sandbox.project.join("shared.txt"), "SHARED_SAMPLE")?;
    std::fs::write(sandbox.project.join("another.txt"), FILE_ONLY)?;
    let config = config.to_str().context("fixture path")?;
    let mut terminal = issuer.terminal(
        sandbox,
        "worker-files",
        "codex",
        &["--config", config],
        &["↵ send", "future-model"],
    )?;
    issuer.provider.worker_call.store(true, SeqCst);
    terminal.send(b"grant this part\r")?;
    frame(
        &mut terminal,
        &[
            "Permission request",
            "native file read",
            "shared.txt",
            "2 session",
        ],
        "",
    )?;
    terminal.send(b"2")?;
    frame(&mut terminal, &["REPLY_ALPHA", "1 turn", "↵ send"], "")?;
    issuer.provider.worker_call.store(true, SeqCst);
    terminal.send(b"delegate both\r")?;
    frame(
        &mut terminal,
        &[
            "Permission request",
            "worker 1 for workshop.reader",
            "native file read",
            "another.txt",
            "1 once",
        ],
        "",
    )?;
    ensure!(
        !issuer
            .provider
            .requests
            .lock()
            .unwrap()
            .iter()
            .any(|(_, b)| b.contains(FILE_ONLY))
    );
    terminal.send(b"1")?;
    frame(
        &mut terminal,
        &["REPLY_ALPHA", "2 turns", "↵ send", "worker 1"],
        "",
    )?;
    close(terminal)?;
    {
        let requests = issuer.provider.requests.lock().unwrap();
        let mut calls = 0;
        for (_, body) in requests.iter() {
            if body.contains("You are a temporary worker.") {
                ensure!(!body.contains("ask_user") && !body.contains("grant this part"));
                calls += 1;
            } else {
                ensure!(!body.contains(FILE_ONLY));
            }
        }
        ensure!(calls == 3);
        ensure!(
            requests
                .iter()
                .any(|(_, b)| b.contains("You are a temporary worker.")
                    && b.contains("SHARED_SAMPLE"))
        );
        ensure!(requests.iter().any(|(_, b)| b.contains(FILE_ONLY)));
    }

    issuer.provider.worker_call.store(true, SeqCst);
    let result = issuer.cli(
        sandbox,
        &[
            "--config",
            config,
            "run",
            "--output-format",
            "stream-json",
            "delegate both",
        ],
    )?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let public = std::str::from_utf8(&result.stdout)?;
    let end: Value =
        serde_json::from_str(public.lines().last().context("missing terminal record")?)?;
    ensure!(
        end["detail"]["worker_refusals"] == json!({"permission_required":2,"denied":0}),
        "{end}"
    );
    for protected in [
        FILE_ONLY,
        "SHARED_SAMPLE",
        "shared.txt",
        "another.txt",
        FILE_BRIEF,
    ] {
        ensure!(
            !public.contains(protected)
                && !String::from_utf8_lossy(&result.stderr).contains(protected)
        );
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn worker_file_reviews_name_the_requester_and_reuse_only_covering_grants() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let mut issuer = Issuer::start().await?;
        issuer.mode = "@workshop";
        let result = files(&issuer, &sandbox);
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}
