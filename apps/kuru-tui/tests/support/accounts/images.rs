//! Exercise the real terminal, file permissions and ChatGPT encoder together.
use super::*;
#[cfg(windows)]
use crossterm::event::{KeyCode, KeyModifiers};
use kuru_connectors::images::{MAX_SOURCE_BYTES, PreparedImage, fixture_animated_gif, fixture_png};

fn image_files(sandbox: &Sandbox) -> Result<()> {
    let project = &sandbox.project;
    std::fs::write(project.join("wide.bytes"), fixture_png(4096, 4))?;
    std::fs::write(project.join("small.jpg"), fixture_png(3, 2))?;
    std::fs::write(project.join("unsupported.bin"), b"private-file-body")?;
    std::fs::write(project.join("broken.png"), b"\x89PNG\r\n\x1a\nprivate-data")?;
    std::fs::write(project.join("moving.gif"), fixture_animated_gif())?;
    std::fs::File::create(project.join("huge"))?.set_len(MAX_SOURCE_BYTES as u64 + 1)?;
    Ok(())
}

const BAD_FILES: [(&str, &str); 4] = [
    ("unsupported.bin", "expected a PNG"),
    ("broken.png", "image could not be decoded"),
    ("moving.gif", "animated images are not supported"),
    ("huge", "image file exceeds 20 MiB"),
];

async fn expected(width: u32, height: u32) -> Result<String> {
    let image = PreparedImage::from_bytes(fixture_png(width, height)).await?;
    let kuru_core::ContentBlock::Image {
        media_type,
        data_base64,
    } = image.block()
    else {
        anyhow::bail!("missing checked image")
    };
    Ok(format!("data:{media_type};base64,{}", data_base64.as_str()))
}

fn assert_sent(provider: &Provider, expected: &[String]) -> Result<()> {
    let requests = provider.requests.lock().unwrap();
    let mut observed = false;
    for (account, body) in requests.iter() {
        ensure!(account == FIRST && !body.contains("wide.bytes"));
        if !body.contains("Describe picture") {
            continue;
        }
        let request: Value = serde_json::from_str(body)?;
        ensure!(
            body.matches("data:image/png;base64,").count() == expected.len(),
            "extra payload outside typed image blocks"
        );
        let mut images = Vec::new();
        for message in request["input"]
            .as_array()
            .context("missing provider input")?
        {
            for block in message["content"].as_array().into_iter().flatten() {
                if block["type"] == "input_image" {
                    ensure!(message["role"] == "user");
                    images.push(block["image_url"].as_str().context("missing pixels")?);
                }
            }
        }
        ensure!(
            images == expected,
            "received {} distinct image blocks, expected {}",
            images.len(),
            expected.len()
        );
        observed = true;
    }
    ensure!(observed, "no provider turn received the prompt");
    Ok(())
}

fn open_panel(terminal: &mut Terminal, count: usize) -> Result<()> {
    #[cfg(unix)]
    terminal.send(b"\x1bi")?;
    #[cfg(windows)]
    terminal.committed_key(KeyCode::Char('i'), KeyModifiers::ALT)?;
    frame(
        terminal,
        &[
            "Attach image",
            &format!("{count} selected"),
            "Delete remove",
            "Pixels are not redacted",
        ],
        "Path › ",
    )
}

fn submit(terminal: &mut Terminal) -> Result<()> {
    #[cfg(unix)]
    return terminal.send(b"\r");
    #[cfg(windows)]
    return terminal.committed_key(KeyCode::F(9), KeyModifiers::NONE);
}

fn attach(terminal: &mut Terminal, path: &str) -> Result<()> {
    open_panel(terminal, 0)?;
    terminal.send(path.as_bytes())?;
    frame(terminal, &["Attach image"], &format!("Path › {path}"))?;
    submit(terminal)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn terminal_checks_scales_removes_and_sends_only_reviewed_pixels() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        image_files(&sandbox)?;
        let issuer = Issuer::start().await?;
        let sent = [expected(4096, 4).await?];
        let result = (|| {
            ensure!(
                issuer
                    .cli(&sandbox, &["login", "--device"])?
                    .status
                    .success()
            );
            let mut terminal = issuer.terminal(
                &sandbox,
                "attach-file",
                "codex",
                &[],
                &["↵ send", "future-model"],
            )?;
            let draft = "Describe picture";
            terminal.send(draft.as_bytes())?;
            frame(&mut terminal, &["Alt+I images"], draft)?;
            for (path, reason) in BAD_FILES {
                attach(&mut terminal, path)?;
                frame(
                    &mut terminal,
                    &["Image not attached", reason, "0 turns"],
                    draft,
                )?;
            }
            attach(&mut terminal, "small.jpg")?;
            frame(&mut terminal, &["Images 1", "3×2", "Alt+I manage"], draft)?;
            open_panel(&mut terminal, 1)?;
            frame(&mut terminal, &["small.jpg", "Image 1", "3×2"], "Path › ")?;
            #[cfg(unix)]
            terminal.send(b"\x1b[3~")?;
            #[cfg(windows)]
            terminal.committed_key(KeyCode::Delete, KeyModifiers::NONE)?;
            frame(&mut terminal, &["0 selected", "Image removed"], "Path › ")?;
            escape(&mut terminal)?;
            frame(&mut terminal, &["Alt+I images"], draft)?;
            attach(&mut terminal, "wide.bytes")?;
            frame(
                &mut terminal,
                &["Images 1", "4096×4 → 2048×2", "Alt+I manage"],
                draft,
            )?;
            ensure!(issuer.provider.calls() == 0);
            std::fs::write(sandbox.project.join("wide.bytes"), b"unreviewed")?;
            submit(&mut terminal)?;
            frame(
                &mut terminal,
                &["[image: image/png]", "1 turn", "REPLY_ALPHA", "↵ send"],
                "",
            )?;
            assert_sent(&issuer.provider, &sent)?;
            close(terminal)
        })();
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tool_pixels_follow_one_subscription_call_and_only_metadata_reaches_the_terminal()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        image_files(&sandbox)?;
        let issuer = Issuer::start().await?;
        let pixels = expected(4096, 4).await?;
        let result = inspect_image_tool(&sandbox, &issuer, &pixels);
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

fn inspect_image_tool(sandbox: &Sandbox, issuer: &Issuer, pixels: &str) -> Result<()> {
    let args = ["tool", "image_read", "--args", r#"{"path":"wide.bytes"}"#];
    let direct = issuer.cli(sandbox, &args)?;
    let metadata = run_value(&direct)?;
    ensure!(
        metadata
            == json!({"media_type":"image/png","scaled":true,"width":2048,"height":2,"original_width":4096,"original_height":4})
    );
    ensure!(!String::from_utf8_lossy(&direct.stderr).contains("iVBOR"));
    ensure!(
        issuer
            .cli(sandbox, &["login", "--device"])?
            .status
            .success()
    );
    issuer.provider.image_call.store(true, SeqCst);
    let mut terminal = issuer.terminal(
        sandbox,
        "tool-pixels",
        "codex",
        &[],
        &["↵ send", "future-model"],
    )?;
    terminal.send(b"Inspect project diagram\r")?;
    frame(
        &mut terminal,
        &["image_read", "REPLY_ALPHA", "1 turn", "↵ send"],
        "",
    )?;
    #[cfg(unix)]
    terminal.send(b"\x1b[17~\x1b[18~")?;
    #[cfg(windows)]
    for key in [6, 7] {
        terminal.committed_key(KeyCode::F(key), KeyModifiers::NONE)?;
    }
    frame(
        &mut terminal,
        &["PNG · 4096×4 → 2048×2 · private image", "Complete"],
        "",
    )?;
    ensure!(!String::from_utf8_lossy(&terminal.output).contains("iVBOR"));
    close(terminal)?;
    let mut deliveries = 0;
    for (account, body) in issuer.provider.requests.lock().unwrap().iter() {
        ensure!(account == FIRST);
        if !body.contains("data:image/") {
            continue;
        }
        let request: Value = serde_json::from_str(body)?;
        let reply = request["input"]
            .as_array()
            .context("missing input")?
            .iter()
            .find(|row| row["type"] == "function_call_output" && row["call_id"] == "read-graph")
            .context("pixels appeared outside the image call")?;
        let blocks = &reply["output"];
        ensure!(blocks[0]["type"] == "input_text" && blocks[1]["type"] == "input_image");
        ensure!(
            serde_json::from_str::<Value>(blocks[0]["text"].as_str().context("missing size")?)?
                == metadata
        );
        ensure!(blocks[1]["image_url"] == pixels && body.matches("data:image/").count() == 1);
        deliveries += 1;
    }
    ensure!(
        deliveries == 1,
        "expected one image tool continuation, saw {deliveries}"
    );

    let config = sandbox.project.join(".kuru");
    std::fs::create_dir_all(&config)?;
    let denied_args: Vec<_> = std::iter::once("--trust-workspace-once")
        .chain(args)
        .collect();
    for (tool, action, category) in [
        ("image_read", "ask", "permission_required"),
        ("file_read", "deny", "permission_denied"),
    ] {
        std::fs::write(
            config.join("config.toml"),
            format!(
                "[[permissions]]\nselector={{kind='native', name='{tool}'}}\naction='{action}'\npath='wide.bytes'\n"
            ),
        )?;
        refusal(
            &issuer.cli(sandbox, &denied_args)?,
            3,
            "image_read",
            category,
            "tool permission",
        )?;
    }
    Ok(())
}

fn run_value(output: &Output) -> Result<Value> {
    ensure!(
        output.status.success(),
        "image run failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    ensure!(!String::from_utf8_lossy(&output.stdout).contains("data:image/"));
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn refusal(output: &Output, code: i32, tool: &str, category: &str, reason: &str) -> Result<()> {
    let stderr = std::str::from_utf8(&output.stderr)?;
    ensure!(
        output.status.code() == Some(code) && output.stdout.is_empty(),
        "expected status {code}: {stderr}"
    );
    let report: Value =
        serde_json::from_str(stderr.lines().next_back().context("missing diagnostic")?)?;
    ensure!(
        report["error"] == category && report["tool"] == tool && stderr.contains(reason),
        "unexpected refusal: {stderr}"
    );
    ensure!(!stderr.contains("private-data") && !stderr.contains("private-file-body"));
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn headless_images_use_ordered_checked_pixels_on_first_send_and_exact_retry() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial=super::super::SERIAL.lock().await;
        let sandbox=Sandbox::warmed().await?;
        image_files(&sandbox)?;
        let issuer=Issuer::start().await?;
        let sent=[expected(4096,4).await?,expected(3,2).await?];
        let result=(||{
            ensure!(issuer.cli(&sandbox,&["login","--device"])?.status.success());
            let args=["run","Describe picture","--image","wide.bytes","--image","small.jpg","--turn-id","pictures","--json"];
            // A file on stdin must compose to the same bytes as the later
            // argv retry. Windows uses the owned command's closed stdin.
            #[cfg(unix)]
            let first={
                let path=sandbox.project.join("prompt.txt");
                std::fs::write(&path,args[1])?;
                sandbox.command("codex").envs(issuer.env())
                    .args(["--mode","freudian","-c","max_rounds=1","run"]).args(&args[2..])
                    .stdin(std::fs::File::open(path)?).output()?
            };
            #[cfg(windows)]
            let first=issuer.cli(&sandbox,&args)?;
            let value=run_value(&first)?;
            ensure!(std::str::from_utf8(&first.stderr)?.contains("Image 1 scaled from 4096×4 to 2048×2"));
            assert_sent(&issuer.provider,&sent)?;
            let session=value["session"].as_str().context("missing session")?;
            let before=(issuer.provider.calls(),issuer.provider.catalogs.load(SeqCst));
            let retry=[&["--resume",session][..],&args].concat();
            ensure!(run_value(&issuer.cli(&sandbox,&retry)?)?==value);
            std::fs::write(sandbox.project.join("small.jpg"),fixture_png(4,3))?;
            let changed=issuer.cli(&sandbox,&retry)?;
            ensure!(changed.status.code()==Some(2),"changed pixels accepted or failed unexpectedly: {}",String::from_utf8_lossy(&changed.stderr));
            for (path,reason) in BAD_FILES {
                let failed=issuer.cli(&sandbox,&["run","do not send","--image","small.jpg","--image",path])?;
                refusal(&failed,2,"file_read","image_rejected",reason)?;
            }
            let config=sandbox.project.join(".kuru");
            std::fs::create_dir_all(&config)?;
            for (action,category) in [("ask","permission_required"),("deny","permission_denied")] {
                std::fs::write(config.join("config.toml"),format!("[[permissions]]\nselector={{kind='native', name='file_read'}}\naction='{action}'\npath='small.jpg'\n"))?;
                let denied=issuer.cli(&sandbox,&["--trust-workspace-once","run","no pixels","--image","small.jpg","--json"])?;
                refusal(&denied,3,"file_read",category,"file_read")?;
            }
            ensure!(before==(issuer.provider.calls(),issuer.provider.catalogs.load(SeqCst)),"failed or reused input reached the issuer");
            Ok(())
        })();
        #[cfg(windows)]
        let result=sandbox.release(result);
        result
    }).await
}
