//! Drive the normal composer, hooks, prompts, public output and export with
//! the test build's fixed audio devices. No microphone, account or speaker.
use super::*;
use crossterm::event::KeyCode;
use std::fs;

fn toggle(terminal: &mut Terminal) -> Result<()> {
    #[cfg(unix)]
    return terminal.send(b"\x1bv");
    #[cfg(windows)]
    return terminal.committed_key(KeyCode::Char('v'), crossterm::event::KeyModifiers::ALT);
}

fn capture(terminal: &Terminal, name: &str) -> Result<()> {
    if let Some(dir) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
        fs::create_dir_all(&dir)?;
        fs::write(
            std::path::PathBuf::from(dir).join(format!("voice-{name}.txt")),
            terminal.screen(),
        )?;
    }
    Ok(())
}

async fn rewrite() -> Result<String> {
    #[cfg(unix)]
    let hook=kuru_core::HookCommand{
        command:"/bin/sh".into(),
        args:vec!["-c".into(),r#"case "$(cat)" in
            *"yes please"*) printf '%s' '{"decision":"rewrite","value":{"input":"approved rewrite"}}' ;;
            *) printf '%s' '{"decision":"deny","reason":"unexpected draft"}' ;; esac"#.into()],
        ..Default::default()
    };
    #[cfg(windows)]
    let hook = {
        kuru_connectors::shell_warmup::warm_up_stock_powershell_hook_launch().await?;
        kuru_core::HookCommand {
            command: kuru_platform::windows::process::system_directory()?
                .join("WindowsPowerShell/v1.0/powershell.exe")
                .to_string_lossy()
                .into_owned(),
            args: [
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                r#"if ([Console]::In.ReadToEnd().Contains('yes please')) {
                [Console]::Out.Write('{"decision":"rewrite","value":{"input":"approved rewrite"}}')
            } else { [Console]::Out.Write('{"decision":"deny","reason":"unexpected draft"}') }"#,
            ]
            .map(String::from)
            .to_vec(),
            ..Default::default()
        }
    };
    Ok(format!("[[hooks.pre_turn]]\n{}", toml::to_string(&hook)?))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_voice_is_an_editable_draft_with_the_same_hook_permissions_and_export_as_typing()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let (mut terminal, mut requests, _server) =
            launch_configured(&sandbox, &rewrite().await?, &[("KURU_TEST_VOICE", "draft")]).await?;
        terminal.send(b"/voice local\r")?;
        frame(&mut terminal, &["Alt+V dictate", "local", "Read aloud off"])?;
        terminal.send(b"/voice read on\r")?;
        frame(&mut terminal, &["Read aloud local"])?;
        toggle(&mut terminal)?;
        frame(
            &mut terminal,
            &["Recording", "local", "Alt+V finish", "Esc discard"],
        )?;
        capture(&terminal, "capture")?;
        #[cfg(unix)]
        terminal.send(b"\x1b[<35;5;5M\x1b[<64;5;5M")?;
        #[cfg(windows)]
        terminal.mouse("up", 5, 5)?;
        toggle(&mut terminal)?;
        palette::draft(&mut terminal, "yes", &["Alt+V dictate", "↵ send"])?;
        terminal.send(b" please")?;
        palette::draft(&mut terminal, "yes please", &["↵ send"])?;
        capture(&terminal, "draft")?;
        ensure!(requests.is_empty(), "dictation sent a turn");
        for method in ["dictated", "typed"] {
            if method == "typed" {
                terminal.send(b"yes please")?;
            }
            terminal.send(b"\r")?;
            let request =
                next_request(&mut terminal, &mut requests, "approved rewrite", "fixture")?;
            ensure!(!contains(&request.body["input"], "yes please"));
            request.finish.send(Some("write:private")).unwrap();
            frame(&mut terminal, &["Permission request", "queued.txt"])?;
            toggle(&mut terminal)?;
            toggle(&mut terminal)?;
            terminal.send(b"4")?;
            let followup =
                next_request(&mut terminal, &mut requests, "approved rewrite", "fixture")?;
            ensure!(!sandbox.project.join("queued.txt").exists());
            followup.finish.send(Some("PUBLIC_REPLY")).unwrap();
            frame(
                &mut terminal,
                &["Playing", "local", "PUBLIC_REPLY", "Esc stop"],
            )?;
            capture(&terminal, method)?;
            ensure!(
                !terminal.screen().contains("› vv"),
                "dictation shortcut leaked into the draft"
            );
            palette::press(&mut terminal, KeyCode::Esc)?;
            frame(&mut terminal, &["Alt+V dictate", "PUBLIC_REPLY", "↵ send"])?;
        }
        terminal.send(b"/voice off\r")?;
        frame(&mut terminal, &["Voice off", "↵ send"])?;
        terminal.send(b"/export voice.md\r")?;
        frame(&mut terminal, &["Exported public session", "↵ send"])?;
        let export = fs::read_to_string(sandbox.project.join("voice.md"))?;
        let turns = export
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|row| row["kind"] == "turn")
            .collect::<Vec<_>>();
        ensure!(turns.len() == 2);
        for turn in turns {
            ensure!(
                contains(&turn["record"]["user_entry"], "yes please"),
                "submitted draft missing"
            );
            ensure!(contains(
                &turn["record"]["terminal_entries"],
                "PUBLIC_REPLY"
            ));
        }
        ensure!(!export.contains("approved rewrite") && !export.contains("KURU_TEST_VOICE"));
        quit(&mut terminal)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_stopping_playback_preserves_the_turn_and_bindings_editor_stops_audio() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let visual = keybindings::editor_command(&sandbox)?;
        let (mut terminal, mut requests, _server) = launch_with_hints(
            &sandbox,
            &[
                ("VISUAL", &visual),
                ("KURU_TEST_EDITOR", "keybindings"),
                ("KURU_TEST_VOICE", "draft"),
            ],
        )
        .await?;
        terminal.send(b"/voice read on\r")?;
        frame(&mut terminal, &["Read aloud local", "↵ send"])?;
        terminal.send(b"first\r")?;
        next(&mut terminal, &mut requests, "first", "fixture")?
            .send(Some("FIRST_REPLY"))
            .unwrap();
        frame(
            &mut terminal,
            &["FIRST_REPLY", "Playing", "Esc stop", "↵ send"],
        )?;
        terminal.send(b"second\r")?;
        let held = next(&mut terminal, &mut requests, "second", "fixture")?;
        palette::press(&mut terminal, KeyCode::Esc)?;
        frame(&mut terminal, &["Read aloud local", "FIRST_REPLY"])?;
        plain::focus(&mut terminal, false)?;
        // Synchronize on a painted input after the focus event, then let the reply settle.
        terminal.send(b"~")?;
        palette::draft(&mut terminal, "~", &["F9 queue"])?;
        held.send(Some("SECOND_REPLY")).unwrap();
        palette::draft(
            &mut terminal,
            "~",
            &["SECOND_REPLY", "Read aloud local", "↵ send"],
        )?;
        plain::focus(&mut terminal, true)?;
        palette::draft(
            &mut terminal,
            "~",
            &["SECOND_REPLY", "Playing", "Esc stop", "↵ send"],
        )?;
        palette::press(&mut terminal, KeyCode::Backspace)?;
        terminal.send(b"/keybindings\r")?;
        frame(
            &mut terminal,
            &["Closed keybindings.toml", "Read aloud local", "↵ send"],
        )?;
        ensure!(!terminal.screen().contains("Playing · local"));
        quit(&mut terminal)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_voice_device_errors_leave_the_existing_draft_usable() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        for (device, notice) in [
            ("missing", "Audio unavailable"),
            ("denied", "Audio access denied"),
        ] {
            let sandbox = Sandbox::warmed().await?;
            let (mut terminal, mut requests, _server) =
                launch_with_hints(&sandbox, &[("KURU_TEST_VOICE", device)]).await?;
            terminal.send(b"/voice local\rkeep typing")?;
            palette::draft(&mut terminal, "keep typing", &["Alt+V dictate"])?;
            toggle(&mut terminal)?;
            palette::draft(&mut terminal, "keep typing", &[notice, "Alt+V dictate"])?;
            terminal.send(b"\r")?;
            next(&mut terminal, &mut requests, "keep typing", "fixture")?
                .send(Some("TYPED_DONE"))
                .unwrap();
            frame(&mut terminal, &["TYPED_DONE", "↵ send"])?;
            quit(&mut terminal)?;
        }
        Ok(())
    })
    .await
}
