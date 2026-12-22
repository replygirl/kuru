//! Verify the actual code cells sent by Kuru, after the final cursor placement.
use std::{net::SocketAddr, path::Path};

use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    routing::{get, post},
};
use serde_json::{Value, json};

use super::Sandbox;

const CODE: &str = "let answer = \"lime\"; // stem";

async fn provider() -> Result<(SocketAddr, tokio::task::JoinHandle<()>)> {
    let app = Router::new()
        .route(
            "/v1/models",
            get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }),
        )
        .route(
            "/v1/responses",
            post(|Json(request): Json<Value>| async move {
                let text = if request["instructions"]
                    .as_str()
                    .is_some_and(|s| s.contains("Phase: speak and act"))
                {
                    format!("```rust\n{CODE}\n```")
                } else {
                    "peer".into()
                };
                let event = json!({"type":"response.completed","response":{
                    "id":"syntax","status":"completed",
                    "output":[{"type":"message","content":[{"type":"output_text","text":text}]}],
                    "usage":{"input_tokens":8,"output_tokens":5}
                }});
                (
                    [("content-type", "text/event-stream")],
                    format!("data: {event}\n\n"),
                )
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    Ok((
        listener.local_addr()?,
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        }),
    ))
}

fn configure(path: &Path, addr: SocketAddr, theme: &str) -> Result<()> {
    std::fs::write(
        path,
        format!(
            "api_base='http://{addr}/v1'\napi_key_env='KURU_SYNTAX_FIXTURE'\nmax_rounds=1\n[ui]\ntheme='{theme}'\n"
        ),
    )?;
    Ok(())
}

fn check_frame(output: &[u8], rows: u16, cols: u16, enabled: bool) -> Result<Vec<String>> {
    let mut parser = vt100::Parser::new(rows, cols, 0);
    parser.process(output);
    let screen = parser.screen();
    let physical = screen.rows(0, cols).collect::<Vec<_>>();
    let row = physical
        .iter()
        .position(|line| line.contains(CODE))
        .context("missing code in completed frame")?;
    let mut colors = Vec::new();
    for word in ["let", "answer", "\"lime\"", "// stem"] {
        let line = &physical[row];
        let column = line[..line.find(word).unwrap()].chars().count() as u16;
        let cell = screen
            .cell(row as u16, column)
            .context("code cell was outside frame")?;
        if enabled {
            ensure!(
                cell.fgcolor() != cell.bgcolor() && !colors.contains(&cell.fgcolor()),
                "collapsed {word} in {cols} columns at {column}: {colors:?}\n{line}"
            );
        } else {
            ensure!(
                cell.fgcolor() == vt100::Color::Default && cell.bgcolor() == vt100::Color::Default
            );
        }
        colors.push(cell.fgcolor());
    }
    let block = physical
        .get(row.saturating_sub(1)..=row + 1)
        .context("cropped fence")?;
    ensure!(
        block[0].contains("┌─ rust") && block[2].contains("└─"),
        "missing fence: {block:?}"
    );
    // With no background the terminal can leave trailing cells untouched.
    // Compare actual visible columns, treating an empty cell as a blank.
    Ok((row - 1..=row + 1)
        .map(|y| {
            (0..cols)
                .map(|x| match screen.cell(y as u16, x).unwrap().contents() {
                    "" => " ",
                    symbol => symbol,
                })
                .collect::<String>()
        })
        .collect())
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn syntax_real_pty_matches_both_themes_and_plain_fenced_rows() -> Result<()> {
    use super::{EXIT_TIMEOUT, READY_TIMEOUT, Server, Terminal, color_escapes};
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let (address, server) = provider().await?;
        let _server = Server(server);
        let config = sandbox.root.path().join("highlight.toml");
        for (width, term, colorterm, depth) in [
            (120, "xterm-256color", "truecolor", (true, false, false)),
            (80, "xterm-256color", "", (false, true, false)),
            (40, "xterm", "", (false, false, true)),
        ] {
            let mut expected = None;
            for (theme, enabled) in [("dark", true), ("light", true), ("light", false)] {
                configure(&config, address, theme)?;
                let mut command = sandbox.command("responses");
                command
                    .args(["--model", "fixture", "--config"])
                    .arg(&config)
                    .env("KURU_SYNTAX_FIXTURE", "fixture")
                    .env("KURU_REDUCED_MOTION", "1")
                    .env("TERM", term)
                    .env("COLORTERM", colorterm);
                if !enabled {
                    if width == 80 {
                        command.env("TERM", "unknown-terminal");
                    } else {
                        command.env("NO_COLOR", "1");
                    }
                }
                let mut terminal = Terminal::spawn(command, 32, width)?;
                terminal.wait_composer_frame(&["enter send"], sandbox.startup_timeout)?;
                terminal.send(b"Code please\r")?;
                terminal
                    .wait_composer_frame(&["┌─ rust", CODE, "└─", "enter send"], READY_TIMEOUT)?;
                let block = check_frame(&terminal.output, 32, width, enabled)?;
                if let Some(ref previous) = expected {
                    assert_eq!(previous, &block);
                }
                expected = Some(block);
                let colors = color_escapes(&terminal.output);
                assert_eq!(
                    (colors.rgb, colors.indexed, colors.ansi16),
                    if enabled {
                        depth
                    } else {
                        (false, false, false)
                    }
                );
                terminal.send(b"/quit\r")?;
                terminal.wait_exit(EXIT_TIMEOUT)?;
                terminal.assert_restored()?;
            }
        }
        Ok(())
    })
    .await
}

#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_conpty_syntax_in_completed_reply() -> Result<()> {
    use super::{EXIT, ProviderServer, READY, SERIAL};
    let _serial = SERIAL.lock().await;
    let sandbox = Sandbox::warmed().await?;
    let outcome = async {
        let (address, server) = provider().await?;
        let _server = ProviderServer(server);
        let config = sandbox.root.join("highlight.toml");
        configure(&config, address, "dark")?;
        let mut terminal = sandbox.start(
            "syntax",
            "app",
            &[
                "--model",
                "fixture",
                "--config",
                config.to_str().context("config path")?,
            ],
            true,
            "responses",
            &[("KURU_SYNTAX_FIXTURE", "fixture")],
        )?;
        terminal.frame_text(&["enter send"], sandbox.startup)?;
        terminal.send(b"Code please\r")?;
        terminal.frame_text(&["┌─ rust", CODE, "└─", "enter send"], READY)?;
        check_frame(&terminal.output, 38, 130, true)?;
        terminal.send(b"/quit\r")?;
        assert_eq!(terminal.finish(EXIT)?["status"], 0);
        Ok(())
    }
    .await;
    sandbox.release(outcome)
}
