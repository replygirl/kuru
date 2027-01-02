//! Check recorded tool content in completed terminal frames.

use std::{net::SocketAddr, path::Path, sync::Arc};

use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    routing::{get, post},
};
use serde_json::{Value, json};

use super::Sandbox;

const BEFORE: &str = "first\n\tlet tone = \"warm\"; // note\nthree\nfour\nuntouched-middle\nsix\nseven\n// old phrase\nnine\n";
const WARM: &str = "-    let tone = \"warm\"; // note";
const COOL: &str = "+    let tone = \"cool\"; // note";

fn edit(path: &str) -> Value {
    json!({"type":"function_call","call_id":"edit-card","name":"file_edit",
        "arguments":json!({"path":path,"hunks":[
            {"before":"let tone = \"","old":"warm","after":"\";","replacement":"cool"},
            {"before":"// ","old":"old","after":" phrase","replacement":"new"}
        ]}).to_string()})
}

fn setup(project: &Path) -> Result<()> {
    std::fs::write(project.join("tones.rs"), BEFORE)?;
    Ok(())
}

async fn provider(
    listener: tokio::net::TcpListener,
    routes: Router,
    calls: Vec<Value>,
    release: Arc<tokio::sync::Notify>,
) {
    let app = routes
        .route(
            "/v1/models",
            get(|| async { Json(json!({"data":[{"id":"fixture"}]})) }),
        )
        .route(
            "/v1/responses",
            post(move |Json(request): Json<Value>| {
                let calls = calls.clone();
                let release = release.clone();
                async move {
                    let speaking = request["instructions"]
                        .as_str()
                        .is_some_and(|text| text.contains("Phase: speak and act"));
                    let continued = request["input"].as_array().is_some_and(|items| {
                        items
                            .iter()
                            .any(|item| item["type"] == "function_call_output")
                    });
                    let output = if speaking && !continued {
                        Value::Array(calls)
                    } else {
                        if speaking {
                            tokio::time::timeout(
                                std::time::Duration::from_secs(90),
                                release.notified(),
                            )
                            .await
                            .expect("terminal never released held completion");
                        }
                        let text = if speaking { "CARDS_FINAL" } else { "peer" };
                        json!([{"type":"message","content":[{"type":"output_text","text":text}]}])
                    };
                    let event = json!({"type":"response.completed","response":{
                        "id":"cards","status":"completed","output":output,
                        "usage":{"input_tokens":12,"output_tokens":10}
                    }});
                    (
                        [("content-type", "text/event-stream")],
                        format!("data: {event}\n\n"),
                    )
                }
            }),
        );
    axum::serve(listener, app).await.unwrap();
}

fn configure(path: &Path, address: SocketAddr, theme: &str) -> Result<()> {
    std::fs::write(
        path,
        format!(
            "provider='responses'\nmodel='fixture'\nmode='freudian'\napi_base='http://{address}/v1'\napi_key_env='KURU_CARD_KEY'\nmax_rounds=3\nallow_write=true\ndream_every=0\ndream_on_exit=false\n[ui]\ntheme='{theme}'\n"
        ),
    )?;
    Ok(())
}

fn check_changes(screen: &vt100::Screen, cols: u16, enabled: bool) -> Result<()> {
    let rows = screen.rows(0, cols).collect::<Vec<_>>();
    ensure!(!screen.contents().contains("untouched-middle"));
    for (line, word) in [
        (WARM, "warm"),
        (COOL, "cool"),
        ("-// old phrase", "old"),
        ("+// new phrase", "new"),
    ] {
        let y = rows
            .iter()
            .position(|row| row.contains(line))
            .with_context(|| format!("missing edit {line} in {rows:?}"))?;
        let start = rows[y].find(line).unwrap();
        let cell = |part: &str| {
            // The three UTF-8 bytes of a live turn’s rule occupy one cell.
            let byte = start + line.find(part).unwrap();
            let column = unicode_width::UnicodeWidthStr::width(&rows[y][..byte]);
            screen.cell(y as u16, column as u16).unwrap()
        };
        ensure!(
            cell(word).underline() && !cell(" ").underline(),
            "emphasis missing on {line}"
        );
        if line.contains("tone") {
            let mut colors = Vec::new();
            for token in ["let", word, "// note"] {
                let color = cell(token).fgcolor();
                if enabled {
                    ensure!(
                        color != cell(token).bgcolor() && !colors.contains(&color),
                        "collapsed syntax {token} in {line}"
                    );
                } else {
                    ensure!(color == vt100::Color::Default);
                }
                colors.push(color);
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
mod unix {
    use super::*;
    use crate::{
        EXIT_TIMEOUT, MixedCatalogState, READY_TIMEOUT, Server, Terminal, live_mcp,
        projected_mcp_name,
    };
    use kuru_core::{
        Config, McpConfig, NativeTool, PermissionAction, PermissionRule, PermissionSelector,
    };

    const SELECT: &[u8] = b"\x1b[17~";
    const TOGGLE: &[u8] = b"\x1b[18~";
    const PREVIOUS: &[u8] = b"\x1b[17;2~";
    const MORE: &[u8] = b"\x1b[18;2~";

    // Only this child needs the connector test resolver for an exact loopback
    // web fixture. It runs the normal terminal, harness, memory and host.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "subprocess entry for the tool-card PTY"]
    async fn card_harness() -> Result<()> {
        kuru_memory::test_support::closing(async {
            use kuru_connectors::{CheckpointStore, ToolHost};
            use kuru_platform::fs::{Directory, NameRetention, Privacy};
            let cwd = std::env::current_dir()?;
            let state = cwd.parent().context("fixture root")?.join("card-state");
            let addr: SocketAddr = std::env::var("KURU_CARD_SERVER")?.parse()?;
            ensure!(addr.ip().is_loopback());
            let mut config: Config =
                toml::from_str(&std::fs::read_to_string(cwd.with_file_name("cards.toml"))?)?;
            config.allow_shell = true;
            config.permissions = vec![
                PermissionRule {
                    action: PermissionAction::Allow,
                    selector: PermissionSelector::native(NativeTool::WebFetch),
                    path: None,
                },
                PermissionRule {
                    action: PermissionAction::Allow,
                    selector: PermissionSelector::mcp("live", "effect")?,
                    path: None,
                },
            ];
            config.mcp.insert(
                "live".into(),
                McpConfig {
                    url: Some(format!("http://{addr}/mcp/live")),
                    ..Default::default()
                },
            );
            let root = Arc::new(Directory::open(
                &cwd,
                Privacy::Inherited,
                NameRetention::Movable,
            )?);
            let tools = ToolHost::with_retained_root(root.clone(), &config)?
                .with_checkpoint_store(Arc::new(CheckpointStore::new(&state, root)?))?
                .with_web_fetch_test_route("cards.fixture", addr);
            let provider = kuru_connectors::provider(&config, &cwd, &state).await?;
            let memory = kuru_memory::MemoryStore::temporary().await?;
            let harness =
                kuru_runtime::Harness::with_tool_host(config, &cwd, memory, provider, None, tools)
                    .await?;
            kuru::ui::run(harness, vec![]).await
        })
        .await
    }

    fn calls(project: &Path, port: u16) -> Result<Vec<Value>> {
        setup(project)?;
        std::fs::write(project.join("large.zzz"), "remove this\n".repeat(23))?;
        std::fs::write(project.join("obsolete.txt"), "old copy\n")?;
        std::fs::create_dir(project.join("records"))?;
        let page = (1..=19)
            .map(|n| format!("\tEntry-{n:02}\n"))
            .collect::<String>();
        std::fs::write(project.join("records/list.txt"), page)?;
        let mut calls = vec![edit("tones.rs")];
        for (name, arguments) in [
            (
                "file_write",
                json!({"path":"large.zzz","content":"add this\n"}),
            ),
            ("file_delete", json!({"path":"obsolete.txt"})),
            ("file_list", json!({"path":"records"})),
            ("grep", json!({"pattern":"Entry-03", "path":"records"})),
            ("glob", json!({"pattern":"**/*.txt"})),
            (
                "file_read",
                json!({"path":"records/list.txt","offset":2,"limit":16}),
            ),
            (
                "shell",
                json!({"command":"printf run >> invoked; printf HELLO; printf WARN >&2"}),
            ),
            (
                "web_fetch",
                json!({"url":format!("http://cards.fixture:{port}/value")}),
            ),
            (&projected_mcp_name("live", "effect"), json!({})),
        ] {
            calls.push(json!({"type":"function_call","call_id":format!("card-{}",calls.len()),"name":name,"arguments":arguments.to_string()}));
        }
        Ok(calls)
    }

    fn folded(terminal: &mut Terminal, name: &str, absent: &str) -> Result<()> {
        let start = terminal.output.len();
        terminal.send(TOGGLE)?;
        terminal.wait("card folded", READY_TIMEOUT, |terminal| {
            let screen = terminal.screen();
            Ok(terminal.completed_frame_after(start)
                && screen.contains(name)
                && !screen.contains(absent))
        })
    }

    fn exercise(terminal: &mut Terminal, width: u16, colors: bool) -> Result<()> {
        terminal.send(SELECT)?;
        terminal.wait_composer_frame(&["▸ file_edit", "tones.rs", "Complete"], READY_TIMEOUT)?;
        terminal.send(TOGGLE)?;
        terminal.wait_composer_frame(
            &[
                WARM,
                COOL,
                " first",
                " nine",
                "@@ -1,4",
                "@@ -6,4",
                "draft remains",
            ],
            READY_TIMEOUT,
        )?;
        let mut parser = vt100::Parser::new(40_u16.try_into()?, width.try_into()?, 0);
        parser.process(&terminal.output);
        check_changes(parser.screen(), width, colors)?;
        crate::mouse::check_header(terminal, WARM)?;
        folded(terminal, "file_edit", WARM)?;
        for (tool, expected) in [
            (
                "file_write",
                &[
                    "-remove this",
                    "+add this",
                    "8 lines hidden",
                    "Shift+F7 more",
                ][..],
            ),
            ("file_delete", &["-old copy"][..]),
            ("file_list", &["1 entry", "file  list.txt"][..]),
            ("grep", &["records/list.txt:3", "Entry-03"][..]),
            ("glob", &["1 match", "records/list.txt"][..]),
            (
                "file_read",
                &[
                    "from line 2 of 19",
                    "next offset 18",
                    "Entry-02",
                    "Shift+F7 more",
                ][..],
            ),
            (
                "shell",
                &["exit 0", "stdout", "HELLO", "stderr", "WARN"][..],
            ),
            ("web_fetch", &["untrusted response", "WEB_BODY"][..]),
            ("live/effect", &["content", "live-effect"][..]),
        ] {
            terminal.send(SELECT)?;
            terminal.wait_composer_frame(
                &[&format!("▸ {tool}"), "Complete", "draft remains"],
                READY_TIMEOUT,
            )?;
            terminal.send(TOGGLE)?;
            terminal.wait_composer_frame(expected, READY_TIMEOUT)?;
            if tool == "file_write" {
                terminal.send(MORE)?;
                terminal
                    .wait_composer_frame(&["-remove this", "Shift+F7 overview"], READY_TIMEOUT)?;
                ensure!(!terminal.screen().contains("8 lines hidden"));
                ensure!(terminal.screen().matches("-remove this").count() > 16);
                terminal.send(MORE)?;
                terminal.wait_composer_frame(expected, READY_TIMEOUT)?;
            } else if tool == "file_read" {
                ensure!(!terminal.screen().contains("Entry-17"));
                terminal.send(MORE)?;
                terminal.wait_composer_frame(&["Entry-17", "draft remains"], READY_TIMEOUT)?;
            }
            folded(terminal, tool, expected[0])?;
        }
        terminal.send(PREVIOUS)?;
        terminal.wait_composer_frame(&["▸ web_fetch", "draft remains"], READY_TIMEOUT)?;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn real_pty_tool_cards_inspect_every_public_shape_without_replay() -> Result<()> {
        kuru_memory::test_support::closing(async {
            for (width, theme, colors) in [
                (80, "light", true),
                (120, "dark", true),
                (80, "dark", false),
            ] {
                let sandbox = Sandbox::warmed().await?;
                let state = MixedCatalogState::default();
                let routes = Router::new()
                    .route("/mcp/live", post(live_mcp))
                    .with_state(state.clone())
                    .route("/value", get(|| async { "WEB_BODY" }));
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
                let address = listener.local_addr()?;
                let release = Arc::new(tokio::sync::Notify::new());
                let _server = Server(tokio::spawn(provider(
                    listener,
                    routes,
                    calls(&sandbox.project, address.port())?,
                    release.clone(),
                )));
                configure(&sandbox.root.path().join("cards.toml"), address, theme)?;
                let mut command = std::process::Command::new(std::env::current_exe()?);
                command
                    .args([
                        "--exact",
                        "tool_cards::unix::card_harness",
                        "--ignored",
                        "--nocapture",
                        "--test-threads=1",
                    ])
                    .current_dir(&sandbox.project)
                    .env("KURU_CARD_SERVER", address.to_string())
                    .env("KURU_CARD_KEY", "fixture")
                    .env("KURU_REDUCED_MOTION", "1")
                    .env("TERM", "xterm-256color")
                    .env("COLORTERM", "truecolor")
                    .env_remove("NO_COLOR");
                if !colors {
                    command.env("NO_COLOR", "1");
                }
                let mut terminal = Terminal::spawn(command, 40, width)?;
                terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
                terminal.submit("exercise the tools")?;
                terminal.wait_composer_frame(&["Pending 7/12", "esc cancel"], READY_TIMEOUT)?;
                state.release.notify_one();
                terminal
                    .wait_composer_frame(&["file_edit", "Complete", "esc cancel"], READY_TIMEOUT)?;
                terminal.send(SELECT)?;
                terminal.send(TOGGLE)?;
                terminal.wait_composer_frame(
                    &[WARM, COOL, "+// new phrase", "esc cancel"],
                    READY_TIMEOUT,
                )?;
                // Exercise the live rule and settled presentation independently.
                check_changes(terminal.frame(), width, colors)?;
                release.notify_one();
                folded(&mut terminal, "file_edit", WARM)?;
                terminal.wait_composer_frame(&["CARDS_FINAL", "↵ send"], READY_TIMEOUT)?;
                terminal.send(PREVIOUS)?;
                terminal.wait_composer_frame(&["▸ live/effect"], READY_TIMEOUT)?;
                terminal.send(b"draft remains")?;
                exercise(&mut terminal, width, colors)?;
                let start = terminal.output.len();
                terminal.resize(30, if width == 80 { 120 } else { 80 })?;
                terminal.wait("completed resize", READY_TIMEOUT, |terminal| {
                    Ok(terminal.completed_frame_after(start))
                })?;
                terminal.wait_composer_frame(&["▸ web_fetch", "draft remains"], READY_TIMEOUT)?;
                terminal.send(&[0x7f; "draft remains".len()])?;
                terminal.wait_composer_frame(&["What shall we explore"], READY_TIMEOUT)?;
                crate::mouse::exercise(&mut terminal, width)?;
                crate::mouse::toggle_capture(&mut terminal)?;
                terminal.wait_composer_frame(&["Mouse released"], READY_TIMEOUT)?;
                terminal.send(b"/quit\r")?;
                terminal.wait_exit(EXIT_TIMEOUT)?;
                ensure!(terminal.frame().mouse_protocol_mode() == vt100::MouseProtocolMode::None);
                terminal.assert_restored()?;
                ensure!(std::fs::read_to_string(sandbox.project.join("invoked"))? == "run");
                ensure!(state.calls.lock().unwrap().as_slice() == ["live"]);
            }
            Ok(())
        })
        .await
    }
}

#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_conpty_tool_cards_inspect_changes_and_resize() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use super::{EXIT, ProviderServer, READY, SERIAL};
        use crossterm::event::{KeyCode, KeyModifiers};
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let outcome = async {
            setup(&sandbox.project)?;
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
            let config = sandbox.root.join("cards.toml");
            configure(&config, listener.local_addr()?, "dark")?;
            let release = Arc::new(tokio::sync::Notify::new());
            let _server = ProviderServer(tokio::spawn(provider(
                listener,
                Router::new(),
                vec![edit("tones.rs")],
                release.clone(),
            )));
            let mut terminal = sandbox.start(
                "cards",
                "app",
                &[
                    "--model",
                    "fixture",
                    "--mode",
                    "freudian",
                    "--allow-write",
                    "--config",
                    config.to_str().context("fixture path")?,
                ],
                true,
                "responses",
                &[("KURU_CARD_KEY", "fixture")],
            )?;
            terminal.frame_text(&["↵ send"], sandbox.startup)?;
            // A folded call and its paired reply now fit even at 15 rows.
            // Give both wheel checks genuine preceding local history.
            terminal.command("/units")?;
            terminal.frame_text(&["/units undo ID", "↵ send"], READY)?;
            terminal.committed_text("edit this file")?;
            terminal.composer("edit this file")?;
            terminal.committed_key(KeyCode::Enter, KeyModifiers::NONE)?;
            terminal.frame_text(&["file_edit", "Complete", "esc cancel"], READY)?;
            terminal.committed_key(KeyCode::F(6), KeyModifiers::NONE)?;
            terminal.frame_text(&["▸ file_edit", "tones.rs"], READY)?;
            terminal.committed_key(KeyCode::F(7), KeyModifiers::NONE)?;
            terminal.frame_text(&[WARM, COOL, "+// new phrase", "esc cancel"], READY)?;
            let mut parser =
                vt100::Parser::new(38_u16.try_into().unwrap(), 130_u16.try_into().unwrap(), 0);
            parser.process(&terminal.output);
            check_changes(parser.screen(), 130, true)?;
            release.notify_one();
            for width in [80, 136] {
                terminal.resize(38, width)?;
                terminal.wait("sidebar responds to resize", READY, |terminal| {
                    // The compact toolbar also has a Parts shortcut.
                    terminal.screen().contains("Parts   3") == (width == 136)
                })?;
                terminal.frame_text(&[WARM, COOL, "+// new phrase", "↵ send"], READY)?;
                crate::mouse::check_header(&mut terminal, WARM)?;
            }
            terminal.committed_key(KeyCode::F(7), KeyModifiers::NONE)?;
            terminal.wait("card folded", READY, |terminal| {
                !terminal.screen().contains(WARM)
            })?;
            terminal.frame_text(&["▸ file_edit", "CARDS_FINAL", "↵ send"], READY)?;
            ensure!(!terminal.screen().contains(WARM));
            for width in [80, 120] {
                crate::mouse::exercise(&mut terminal, width)?;
            }
            crate::mouse::toggle_capture(&mut terminal)?;
            terminal.frame_text(&["Mouse released"], READY)?;
            terminal.send(b"/quit\r")?;
            ensure!(terminal.finish(EXIT)?["status"] == 0);
            Ok(())
        }
        .await;
        sandbox.release(outcome)
    })
    .await
}
