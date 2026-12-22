//! Hold each partial message until the terminal has drawn that draft.
//! The same response is replayed for export and headless verification.

use super::*;

const PARTS: &[&str] = &[
    "7. **Plan**\n   - [x] _Done_\n",
    "```ru",
    "st\n**open**",
    "\n```\n| Place | State | Owner | Note |\n| --- | --- | --- | --- |\n| Alpha",
    " | ~~pending~~ | Jane | _ready_ |\n",
    "## [Guide](https://example.org/docs)\n> __Finished__",
];

async fn markdown_response(
    State(gate): State<watch::Receiver<usize>>,
    Json(request): Json<Value>,
) -> Response {
    let speaking = request["instructions"]
        .as_str()
        .is_some_and(|text| text.contains("Phase: speak and act"));
    let start = if speaking { 0 } else { PARTS.len() };
    let stream = stream::unfold((start, gate), move |(phase, mut gate)| async move {
        if phase > PARTS.len() {
            return None;
        }
        if speaking {
            gate.wait_for(|released| *released >= phase).await.ok()?;
        }
        let event = if let Some(delta) = PARTS.get(phase) {
            json!({"type":"response.output_text.delta","item_id":"message","output_index":0,"content_index":0,"delta":delta})
        } else {
            let text = if speaking {
                PARTS.concat()
            } else {
                "peer".into()
            };
            json!({"type":"response.completed","response":{
                "id":"markdown","status":"completed",
                "output":[{"id":"message","type":"message","content":[{"type":"output_text","text":text}]}],
                "usage":{"input_tokens":8,"output_tokens":5}
            }})
        };
        Some((
            Ok::<_, io::Error>(format!("data: {event}\n\n")),
            (phase + 1, gate),
        ))
    });
    (
        [(CONTENT_TYPE, "text/event-stream")],
        Body::from_stream(stream),
    )
        .into_response()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn markdown_real_pty_drafts_links_layout_and_original_source() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let (release, gate) = watch::channel(0);
        let app = Router::new()
            .route(
                "/v1/models",
                get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }),
            )
            .route("/v1/responses", post(markdown_response))
            .with_state(gate);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let config = sandbox.root.path().join("markdown-provider.toml");
        std::fs::write(
            &config,
            format!(
                "api_base='http://{}/v1'\napi_key_env='KURU_FIXTURE_KEY'\nmax_rounds=1\n",
                listener.local_addr()?
            ),
        )?;
        let _server = Server(tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        }));
        let command = || {
            let mut command = sandbox.command("responses");
            command
                .args(["--model", "fixture", "--config"])
                .arg(&config)
                .env("KURU_FIXTURE_KEY", "fixture")
                .env("KURU_REDUCED_MOTION", "1")
                .env_remove("TMUX")
                .env_remove("STY")
                .env_remove("ZELLIJ")
                .env_remove("WT_SESSION");
            command
        };
        for width in [120, 40, 80] {
            let mut child = command();
            child.env(
                "TERM_PROGRAM",
                if width == 40 { "unknown" } else { "WezTerm" },
            );
            if width == 40 {
                child.env("NO_COLOR", "1");
            }
            if width == 80 {
                child.env("TMUX", "test");
            }
            let mut terminal = Terminal::spawn(child, 40, width)?;
            terminal.wait_composer_frame(&["enter send"], sandbox.startup_timeout)?;
            terminal.send(b"12. **Prompt**\r")?;
            if width == 120 {
                for (phase, visible) in [
                    &["7. Plan", "• ☑ Done"][..],
                    &["```ru"],
                    &["┌─ rust", "│ **open**"],
                    &["─┼─", "| Alpha"],
                    &["─┼─", "pending", "ready"],
                    &["Guide", "▎ Finished"],
                ]
                .into_iter()
                .enumerate()
                {
                    release.send(phase)?;
                    terminal.wait_composer_frame(visible, READY_TIMEOUT)?;
                    ensure!(
                        terminal.screen().contains("draft"),
                        "missing draft at {phase}"
                    );
                }
                release.send(PARTS.len())?;
            }
            terminal.wait_composer_frame(
                &[
                    "12. Prompt",
                    "7. Plan",
                    "• ☑ Done",
                    "│ **open**",
                    "Guide",
                    "▎ Finished",
                    "enter send",
                ],
                READY_TIMEOUT,
            )?;
            let screen = terminal.screen();
            let wire = String::from_utf8_lossy(&terminal.output).into_owned();
            if width == 120 {
                ensure!(
                    wire.contains("\x1b]8;;https://example.org/docs\x1b\\Guide\x1b]8;;\x1b\\"),
                    "missing OSC 8"
                );
                ensure!(!screen.contains("https://example.org/docs"));
                terminal.send(b"/export markdown.md\r")?;
                terminal.wait_composer_frame(&["Exported public session"], READY_TIMEOUT)?;
                let export = std::fs::read_to_string(sandbox.project.join("markdown.md"))?;
                ensure!(
                    export.contains(&serde_json::to_string(&PARTS.concat())?)
                        && export.contains("12. **Prompt**"),
                    "the session export lost Markdown source"
                );
            } else {
                ensure!(
                    !wire.contains("\x1b]8;;")
                        && screen.contains("Guide (https://example.org/docs)"),
                    "missing visible fallback at {width}\n{screen}"
                );
            }
            if width == 40 {
                ensure!(
                    screen.contains("• Place: Alpha") && screen.contains("State: pending"),
                    "{screen}"
                );
                let colors = color_escapes(&terminal.output);
                ensure!(
                    !colors.rgb
                        && !colors.indexed
                        && !colors.ansi16
                        && wire.contains("\x1b[3m")
                        && wire.contains("\x1b[1m"),
                    "NO_COLOR lost emphasis or used color"
                );
            } else {
                ensure!(screen.contains("─┼─") && screen.contains(" │ "), "{screen}");
            }
            terminal.send(b"/quit\r")?;
            terminal.wait_exit(EXIT_TIMEOUT)?;
            terminal.assert_restored()?;
        }
        let mut child = command();
        child.args(["run", "12. **Prompt**"]);
        let output =
            headless_piped_output(child, Vec::new(), sandbox.startup_timeout + EXIT_TIMEOUT)
                .await?;
        ensure!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        ensure!(
            std::str::from_utf8(&output.stdout)?.contains(&PARTS.concat()),
            "the headless response lost Markdown source"
        );
        Ok(())
    })
    .await
}
