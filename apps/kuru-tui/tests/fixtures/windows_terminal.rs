#![forbid(unsafe_code)]

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    use anyhow::{Context, ensure};
    use kuru_platform::windows::{
        console::{
            ConsoleModeGuard, ConsoleTitle, TestMouse, configure_test_baseline, inject_focus,
            inject_mouse, title_matches, title_starts_with, virtual_terminal_output_enabled,
        },
        process::{NativeSpawnSpec, StandardStream, inherited_stdio},
    };
    use serde::Deserialize;
    use serde_json::json;
    use std::{
        collections::BTreeMap,
        path::{Path, PathBuf},
        time::Duration,
    };

    if let Some(sequence) = std::env::var_os("KURU_TEST_EDITOR") {
        use std::io::{IsTerminal, Write};
        let mut args = std::env::args_os().skip(1);
        let draft = args.next_back().context("editor draft missing")?;
        ensure!(std::io::stdin().is_terminal() && std::io::stdout().is_terminal());
        let text = std::fs::read_to_string(&draft)?;
        if sequence == "keybindings" {
            ensure!(draft == "keybindings.toml");
            ensure!(text.contains("[composer]") && text.contains("[approval]"));
            std::fs::write(draft, "composer.send=['Ctrl+T']")?;
        } else if args.next().is_some_and(|arg| arg == "two words") {
            ensure!(text == "original");
            let marker = std::fs::read_to_string(&sequence)? + "x";
            let sequence = PathBuf::from(sequence);
            let mut interrupt = if marker == "xx" {
                kuru_platform::windows::console::prepare_test_editor_interrupt()?;
                Some(tokio::signal::windows::ctrl_c()?)
            } else {
                None
            };
            std::fs::write(&sequence, &marker)?;
            println!("EDITOR_READY_{marker}");
            std::io::stdout().flush()?;
            if let Some(signal) = &mut interrupt {
                // Leave time for the parent to recover the draft even if
                // the host fails to deliver a control event.
                tokio::time::timeout(Duration::from_secs(15), signal.recv())
                    .await
                    .context("test editor did not receive Ctrl+C")?
                    .context("test editor interrupt channel closed")?;
                std::fs::write(sequence.with_extension("interrupted"), &marker)?;
                anyhow::bail!("editor interrupted");
            }
            let mut line = String::new();
            std::io::stdin().read_line(&mut line)?;
            std::fs::write(draft, "new first\r\nedited second")?;
            ensure!(line.trim() == "write", "editor requested failure");
        } else {
            ensure!(text == "default");
            std::fs::write(draft, "fallback")?;
        }
        return Ok(());
    }

    fn publish(path: &Path, value: &serde_json::Value) -> anyhow::Result<()> {
        let temporary = path.with_extension("pending");
        std::fs::write(&temporary, serde_json::to_vec(value)?)?;
        std::fs::rename(temporary, path)?;
        Ok(())
    }
    #[derive(Deserialize)]
    struct Plan {
        mode: String,
        binary: PathBuf,
        args: Vec<String>,
        environment: BTreeMap<String, String>,
        cwd: PathBuf,
    }
    let directory = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .context("fixture directory required")?,
    );
    let plan: Plan = serde_json::from_slice(&std::fs::read(directory.join("plan.json"))?)?;
    let before = configure_test_baseline()?;
    ensure!(
        !virtual_terminal_output_enabled(StandardStream::Output),
        "test baseline unexpectedly permits ANSI on stdout"
    );
    let observer = ConsoleModeGuard::capture()?;
    const ORIGINAL_TITLE: &str = "Before Kuru · テスト";
    let title = ConsoleTitle::capture()?;
    title.set(ORIGINAL_TITLE)?;
    ensure!(
        title_matches(ORIGINAL_TITLE)?,
        "could not establish fixture title"
    );
    publish(
        &directory.join("before.json"),
        &json!({"input":before.input,"output":before.output}),
    )?;
    let mut input_events = None;
    let result: anyhow::Result<i32> = async {
        if plan.mode == "partial-error" {
            struct Broken;
            impl std::io::Write for Broken {
                fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                    Err(std::io::Error::other(
                        "injected terminal initialization write failure",
                    ))
                }
                fn flush(&mut self) -> std::io::Result<()> {
                    Ok(())
                }
            }
            let result = kuru::ui::TerminalSession::enter(&mut Broken);
            ensure!(
                result.is_err(),
                "partial initialization fixture did not fail"
            );
            return Ok(1);
        }
        if plan.mode == "error-unwind" {
            let result = (|| -> anyhow::Result<()> {
                let session = kuru::ui::TerminalSession::enter(&mut std::io::stdout())?;
                session.set_mouse_capture(&mut std::io::stdout(), false)?;
                title.set("temporary error fixture")?;
                ensure!(title_matches("temporary error fixture")?);
                ensure!(
                    virtual_terminal_output_enabled(StandardStream::Output),
                    "owned TUI session did not enable the queried stdout VT mode"
                );
                anyhow::bail!("injected post-initialization terminal error")
            })();
            ensure!(
                result.as_ref().is_err_and(|error| error
                    .to_string()
                    .contains("injected post-initialization terminal error")),
                "error fixture failed before its intended post-initialization boundary: {result:?}"
            );
            return Ok(1);
        }
        if plan.mode == "input-events" {
            use crossterm::event::{Event, EventStream, KeyCode, KeyEventKind, KeyModifiers};
            use futures::StreamExt;

            let mut session = kuru::ui::TerminalSession::enter(&mut std::io::stdout())?;
            let mut stream = EventStream::new();
            let mut keys = Vec::new();
            let mut all_characters = String::new();
            let mut filtered_text = String::new();
            let mut record_bytes = 0usize;
            // Reuse the existing terminal fixture's total child deadline and
            // support/windows_terminal.rs's 16 MiB observation bound.
            let captured: anyhow::Result<()> = async {
                tokio::time::timeout(Duration::from_secs(240), async {
                    publish(&directory.join("ready.json"), &json!({"raw_input":true}))?;
                    loop {
                        let event = stream.next().await.context("native input stream ended")??;
                        let Event::Key(key) = event else { continue };
                        let character = match key.code {
                            KeyCode::Char(character) => Some(character),
                            _ => None,
                        };
                        let record = json!({
                            "code":format!("{:?}",key.code),
                            "character":character.map(|character|character.to_string()),
                            "scalar":character.map(u32::from),
                            "kind":format!("{:?}",key.kind),
                            "modifiers":format!("{:?}",key.modifiers),
                            "state":format!("{:?}",key.state),
                        });
                        record_bytes =
                            record_bytes.saturating_add(serde_json::to_vec(&record)?.len());
                        ensure!(
                            record_bytes <= 16 * 1024 * 1024,
                            "native input receipt exceeds fixture observation bound"
                        );
                        keys.push(record);
                        if let Some(character) = character {
                            all_characters.push(character);
                            if key.kind != KeyEventKind::Release
                                && !key.modifiers.contains(KeyModifiers::CONTROL)
                            {
                                filtered_text.push(character);
                            }
                        }
                        if key.code == KeyCode::Enter && key.kind == KeyEventKind::Press {
                            break Ok::<(), anyhow::Error>(());
                        }
                    }
                })
                .await
                .context("native input fixture child deadline exceeded")?
            }
            .await;
            drop(stream);
            let restored = session.restore();
            input_events = Some(json!({
                "keys":keys, "all_characters":all_characters, "filtered_text":filtered_text,
                "error":captured.as_ref().err().map(|error|format!("{error:#}")),
            }));
            captured?;
            restored?;
            return Ok(0);
        }
        let lower = plan.mode == "app-with-lower-integrity";
        let redirect = plan.mode == "app-without-terminal-stdout";
        ensure!(
            lower || redirect || plan.mode == "app",
            "unknown terminal fixture mode"
        );
        // The observer shares the console too. Keep it alive for the
        // editor interrupt, without changing the child process's handler.
        let _interrupt = plan
            .environment
            .contains_key("KURU_TEST_EDITOR")
            .then(tokio::signal::windows::ctrl_c)
            .transpose()?;
        let mut spec = NativeSpawnSpec::new(plan.binary, plan.cwd);
        spec.lifetime = kuru_platform::windows::process::Lifetime::FixtureBreakawayJob;
        spec.args = plan.args.into_iter().map(Into::into).collect();
        spec.environment = plan
            .environment
            .into_iter()
            .map(|(key, value)| (key.into(), value.into()))
            .collect();
        spec.stdin = inherited_stdio(StandardStream::Input)?;
        if !redirect {
            spec.stdout = inherited_stdio(StandardStream::Output)?;
        }
        spec.stderr = inherited_stdio(StandardStream::Error)?;
        if lower {
            // The console host keeps its level. Kuru inherits the lower one.
            kuru_platform::windows::console_input::lower_fixture_integrity()?;
        }
        let mut child = spec.spawn().await?;
        let mut sequence = 0;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(240);
        loop {
            if let Some(status) = child.try_wait()? {
                break Ok(status.code().unwrap_or(-1));
            }
            ensure!(
                tokio::time::Instant::now() < deadline,
                "terminal fixture child deadline exceeded"
            );
            let command = directory.join(format!("control-{sequence}.json"));
            if command.exists() {
                let value: serde_json::Value = serde_json::from_slice(&std::fs::read(command)?)?;
                let reply = if let Some(focus) = value["focus"].as_bool() {
                    inject_focus(focus)?;
                    json!({"focus":focus})
                } else if let Some(mouse) = value["mouse"].as_str() {
                    let action = match mouse {
                        "click" => TestMouse::Click,
                        "up" => TestMouse::ScrollUp,
                        "down" => TestMouse::ScrollDown,
                        _ => anyhow::bail!("unknown mouse fixture action"),
                    };
                    let [x, y]: [i16; 2] = serde_json::from_value(value["position"].clone())?;
                    inject_mouse(action, x, y)?;
                    json!({"mouse":mouse})
                } else if value["mode"].as_bool() == Some(true) {
                    json!({"input":observer.current()?.input})
                } else if value["title"].as_bool() == Some(true) {
                    json!({"active_title":title_starts_with("Kuru | ")?})
                } else if value["cursor"].as_bool() == Some(true) {
                    // On Windows this reads the active CONOUT$ screen buffer,
                    // independently of ConPTY's lossy VT text projection.
                    json!({"cursor":crossterm::cursor::position()?})
                } else {
                    anyhow::bail!("unknown terminal control request");
                };
                publish(&directory.join(format!("ack-{sequence}.json")), &reply)?;
                sequence += 1;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
    .await;
    // Observation belongs to this sibling fixture, after the real application
    // has exited; it does not trust an application-generated restoration claim.
    let after = observer.current()?;
    let restored_title = title_matches(ORIGINAL_TITLE)?;
    publish(
        &directory.join("report.json"),
        &json!({
            "before":{"input":before.input,"output":before.output},
            "after":{"input":after.input,"output":after.output},
            "status":result.as_ref().ok(), "error":result.as_ref().err().map(|error|format!("{error:#}")),
            "input_events":input_events, "restored_title":restored_title
        }),
    )?;
    result?;
    ensure!(before == after, "actual console modes were not restored");
    ensure!(restored_title, "actual console title was not restored");
    Ok(())
}
