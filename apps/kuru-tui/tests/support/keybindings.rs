//! Exercise the actual personal file and keyboard transports on both PTY hosts.
use super::*;
use crossterm::event::KeyCode;
use std::fs;

const EXAMPLE: &str = include_str!("../../../kuru-docs/public/keybindings.toml");

fn file(sandbox: &Sandbox) -> std::path::PathBuf {
    config_path(sandbox)
        .with_file_name("config")
        .join("kuru/keybindings.toml")
}

fn control(terminal: &mut Terminal, key: char) -> Result<()> {
    #[cfg(unix)]
    return terminal.send(&[key as u8 - b'a' + 1]);
    #[cfg(windows)]
    return terminal.committed_key(KeyCode::Char(key), crossterm::event::KeyModifiers::CONTROL);
}

fn capture(terminal: &Terminal, name: &str) -> Result<()> {
    if let Some(dir) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
        fs::create_dir_all(&dir)?;
        fs::write(
            std::path::PathBuf::from(dir).join(format!("bindings-{name}.txt")),
            terminal.screen(),
        )?;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_personal_keys_remap_draft_navigation_and_real_permissions() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let path = file(&sandbox);
        fs::write(&path, EXAMPLE)?;
        let target = sandbox.project.join("queued.txt");
        let (mut requests, _server) = scripted_provider(&sandbox, "").await?;
        let mut terminal = spawn_terminal(&sandbox, false, &[])?;
        #[cfg(unix)]
        terminal.wait_composer_frame(&["Ctrl+T send"], sandbox.startup_timeout)?;
        #[cfg(windows)]
        terminal.frame_text(&["Ctrl+T send"], sandbox.startup)?;
        // A changed file does not swap authorizing keys under a live prompt.
        fs::write(path, "approval.deny=[]")?;
        frame(&mut terminal, &["Ctrl+L", "Ctrl+T send"])?;
        ensure!(!terminal.screen().contains("↵ send"));
        control(&mut terminal, 'l')?;
        let picker = ["Models", "fixture", "Type to filter"];
        #[cfg(unix)]
        terminal.wait_text(&picker, &[])?;
        #[cfg(windows)]
        terminal.text(&picker, READY)?;
        palette::press(&mut terminal, KeyCode::Esc)?;
        // An adjacent slash can form Alt+/ instead of opening the command.
        #[cfg(unix)]
        terminal.wait_text(&["Ctrl+T send"], &["Type to filter"])?;
        frame(&mut terminal, &["Ctrl+T send"])?;
        terminal.resize(48, 128)?;
        terminal.send(b"/help keys")?;
        control(&mut terminal, 't')?;
        frame(
            &mut terminal,
            &[
                "Keyboard shortcuts",
                "keybindings.toml",
                "[approval] once=7/Alt+7",
                "Ctrl+T send",
            ],
        )?;
        capture(&terminal, "wide")?;
        terminal.resize(24, 80)?;
        terminal.send(b"opening")?;
        palette::press(&mut terminal, KeyCode::Enter)?;
        terminal.send(b" thought")?;
        palette::draft(&mut terminal, "opening thought", &["Ctrl+T send"])?;
        ensure!(requests.is_empty());
        control(&mut terminal, 't')?;
        let opening = next(&mut terminal, &mut requests, "opening thought", "fixture")?;
        opening.send(Some("write:REFUSED")).unwrap();
        let review = [
            "Permission request",
            "queued.txt",
            "7 once (Alt+7)",
            "0 deny (Alt+0)",
        ];
        frame(&mut terminal, &review)?;
        ensure!(!terminal.screen().contains("1 once") && !terminal.screen().contains("4 deny"));
        capture(&terminal, "narrow")?;
        terminal.send(b"1")?;
        palette::draft(&mut terminal, "1", &review)?;
        ensure!(!target.exists() && requests.is_empty());
        palette::press(&mut terminal, KeyCode::Backspace)?;
        terminal.send(b"0")?;
        let denied = next(&mut terminal, &mut requests, "opening thought", "fixture")?;
        ensure!(!target.exists());
        denied.send(Some("DECLINED")).unwrap();
        frame(&mut terminal, &["DECLINED", "Ctrl+T send"])?;
        terminal.send(b"another request")?;
        control(&mut terminal, 't')?;
        let another = next(&mut terminal, &mut requests, "another request", "fixture")?;
        another.send(Some("write:REVIEWED")).unwrap();
        frame(&mut terminal, &review)?;
        terminal.send(b"7")?;
        let granted = next(&mut terminal, &mut requests, "another request", "fixture")?;
        assert_eq!(fs::read_to_string(target)?, "REVIEWED");
        granted.send(Some("FINISHED")).unwrap();
        frame(&mut terminal, &["FINISHED", "Ctrl+T send"])?;
        ensure!(requests.is_empty());
        control(&mut terminal, 'c')?;
        finish(&mut terminal)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_personal_keys_reject_bad_entries_before_terminal_takeover() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let path = file(&sandbox);
        for (doc, entry) in [
            ("composer.send=['SpacebarX']", "composer.send"),
            ("composer.extra=['Alt+T']", "composer.extra"),
            ("composer.send=['F9']", "composer.queue"),
            ("navigation.mode=['Ctrl+C']", "navigation.mode"),
            ("approval.deny=[]", "approval.deny"),
        ] {
            fs::write(&path, doc)?;
            #[cfg(unix)]
            let mut terminal = Terminal::spawn(sandbox.command("demo"), 32, 168)?;
            #[cfg(windows)]
            let mut terminal =
                sandbox.start(&format!("bad-keys-{entry}"), "app", &[], true, "demo", &[])?;
            #[cfg(unix)]
            {
                let error = terminal.wait_exit(EXIT).unwrap_err().to_string();
                ensure!(error.starts_with("child failed:"), "{error}");
                terminal.assert_restored()?;
            }
            #[cfg(windows)]
            ensure!(
                terminal.finish(EXIT)?["status"]
                    .as_i64()
                    .is_some_and(|status| status != 0)
            );
            let screen = terminal.screen();
            ensure!(
                screen.contains("keybindings.toml") && screen.contains(entry),
                "{entry}: {screen}"
            );
            ensure!(!String::from_utf8_lossy(&terminal.output).contains("\x1b[?1049h"));
        }
        Ok(())
    })
    .await
}

pub(super) fn editor_command(sandbox: &Sandbox) -> Result<String> {
    #[cfg(unix)]
    let program = {
        use std::os::unix::fs::PermissionsExt;
        let program = sandbox.root.path().join("keys editor");
        fs::write(
            &program,
            r#"#!/bin/sh
set -eu
[ -t 0 ] && [ -t 1 ] && [ "$1" = "keybindings.toml" ] || exit 42
grep -Fq '[composer]' "$1"
grep -Fq '[approval]' "$1"
printf %s "composer.send=['Ctrl+T']" > "$1"
"#,
        )?;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700))?;
        program
    };
    #[cfg(windows)]
    let program = {
        let _ = sandbox;
        std::path::Path::new(env!("CARGO_BIN_EXE_kuru-terminal-windows-fixture"))
    };
    Ok(format!(r#""{}""#, program.display()))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_personal_keys_open_the_defaults_once_and_require_a_restart() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let path = file(&sandbox);
        let visual = editor_command(&sandbox)?;
        let (mut terminal, requests, _server) = launch_with_hints(
            &sandbox,
            &[("VISUAL", &visual), ("KURU_TEST_EDITOR", "keybindings")],
        )
        .await?;
        terminal.send(b"/keybindings ignored\r")?;
        frame(&mut terminal, &["Usage: /keybindings", "↵ send"])?;
        ensure!(!path.exists());
        terminal.send(b"/keybindings\r")?;
        frame(
            &mut terminal,
            &["Closed keybindings.toml", "restart Kuru", "↵ send"],
        )?;
        assert_eq!(fs::read_to_string(&path)?, "composer.send=['Ctrl+T']");
        capture(&terminal, "editor")?;
        // Another invocation sees the edited file. The same editor refuses
        // anything but complete defaults, so the second handoff must fail.
        quit(&mut terminal)?;
        drop(terminal);
        let mut terminal = spawn_terminal(
            &sandbox,
            true,
            &[("VISUAL", &visual), ("KURU_TEST_EDITOR", "keybindings")],
        )?;
        #[cfg(unix)]
        terminal.wait_composer_frame(&["Ctrl+T send"], sandbox.startup_timeout)?;
        #[cfg(windows)]
        terminal.frame_text(&["Ctrl+T send"], sandbox.startup)?;
        terminal.send(b"/keybindings")?;
        control(&mut terminal, 't')?;
        frame(
            &mut terminal,
            &["Editor failed or interrupted", "Ctrl+T send"],
        )?;
        assert_eq!(fs::read_to_string(path)?, "composer.send=['Ctrl+T']");
        ensure!(requests.is_empty());
        control(&mut terminal, 'c')?;
        finish(&mut terminal)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_personal_keys_still_apply_in_the_persons_home_project() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        // -C is the isolated home itself. The ordinary user directory is
        // below it, and a project file with the same name cannot override it.
        let home = &sandbox.project;
        let config = home.join(".config");
        let personal = config.join("kuru");
        fs::create_dir_all(&personal)?;
        fs::copy(
            file(&sandbox).with_file_name("config.toml"),
            personal.join("config.toml"),
        )?;
        fs::write(personal.join("keybindings.toml"), EXAMPLE)?;
        let project = home.join(".kuru");
        fs::create_dir(&project)?;
        fs::write(
            project.join("keybindings.toml"),
            "approval.once=['5']\ncomposer.send=['Ctrl+C']",
        )?;
        #[cfg(unix)]
        let mut terminal = {
            let mut command = sandbox.command("demo");
            command.env("HOME", home).env_remove("XDG_CONFIG_HOME");
            let mut terminal = Terminal::spawn(command, 48, 128)?;
            terminal.wait_composer_frame(&["Ctrl+T send"], sandbox.startup_timeout)?;
            terminal
        };
        #[cfg(windows)]
        let mut terminal = {
            let config = config.to_str().context("fixture path")?;
            let home = home.to_str().context("fixture path")?;
            let mut terminal = sandbox.start(
                "keys-in-home",
                "app",
                &[],
                true,
                "demo",
                &[
                    ("APPDATA", config),
                    ("XDG_CONFIG_HOME", config),
                    ("USERPROFILE", home),
                    ("HOME", home),
                ],
            )?;
            terminal.frame_text(&["Ctrl+T send"], sandbox.startup)?;
            terminal.resize(48, 128)?;
            terminal
        };
        terminal.send(b"/help keys")?;
        control(&mut terminal, 't')?;
        frame(
            &mut terminal,
            &[
                "Keyboard shortcuts",
                "[approval] once=7/Alt+7",
                "Ctrl+T send",
            ],
        )?;
        ensure!(!terminal.screen().contains("once=5"));
        control(&mut terminal, 'c')?;
        finish(&mut terminal)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_mouse_uses_personal_shortcuts_picker_and_queue_tickets() -> Result<()> {
    use super::super::mouse::click_text;
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        fs::write(file(&sandbox), EXAMPLE)?;
        let (mut requests, _server) = scripted_provider(&sandbox, "").await?;
        let mut terminal = spawn_terminal(&sandbox, false, &[])?;
        #[cfg(unix)]
        terminal
            .wait_composer_frame(&["Ctrl+T send", "Ctrl+L fixture"], sandbox.startup_timeout)?;
        #[cfg(windows)]
        terminal.frame_text(&["Ctrl+T send", "Ctrl+L fixture"], sandbox.startup)?;
        terminal.resize(24, 80)?;
        terminal.send(b"visible draft")?;
        palette::draft(&mut terminal, "visible draft", &["Ctrl+T send"])?;
        click_text(&mut terminal, "Ctrl+L fixture")?;
        let picker = ["Models", "later", "Type to filter"];
        #[cfg(unix)]
        terminal.wait_text(&picker, &[])?;
        #[cfg(windows)]
        terminal.text(&picker, READY)?;
        capture(&terminal, "click-picker")?;
        click_text(&mut terminal, "later")?;
        palette::draft(
            &mut terminal,
            "visible draft",
            &["Ctrl+L later", "Ctrl+T send"],
        )?;
        ensure!(requests.is_empty());
        click_text(&mut terminal, "Ctrl+T send")?;
        let opening = next(&mut terminal, &mut requests, "visible draft", "later")?;
        frame(&mut terminal, &["F9 queue"])?;
        terminal.resize(36, 120)?;
        for text in ["DISCARD_THIS", "keep this"] {
            terminal.send(text.as_bytes())?;
            palette::draft(&mut terminal, text, &["F9 queue"])?;
            click_text(&mut terminal, "F9 queue")?;
            frame(&mut terminal, &[text, "Alt+D discard"])?;
        }
        frame(&mut terminal, &["Queued 2", "keep this", "DISCARD_THIS"])?;
        click_text(&mut terminal, "DISCARD_THIS")?;
        frame(&mut terminal, &["› 1", "Alt+D discard"])?;
        capture(&terminal, "click-queue")?;
        click_text(&mut terminal, "Alt+D discard")?;
        frame(&mut terminal, &["Queued 1", "keep this"])?;
        ensure!(!terminal.screen().contains("DISCARD_THIS"));
        click_text(&mut terminal, "Alt+E edit")?;
        palette::draft(&mut terminal, "keep this", &["F9 queue"])?;
        ensure!(requests.is_empty());
        opening.send(Some("MOUSE_DONE")).unwrap();
        palette::draft(&mut terminal, "keep this", &["MOUSE_DONE", "Ctrl+T send"])?;
        capture(&terminal, "click-draft")?;
        ensure!(requests.is_empty());
        control(&mut terminal, 'c')?;
        finish(&mut terminal)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_mouse_approvals_use_remapped_buttons_and_the_exact_pending_tool() -> Result<()> {
    use super::super::mouse::click_text;
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        fs::write(
            file(&sandbox),
            "approval.once=['7','Alt+7']\napproval.deny=['0','Alt+0']\n",
        )?;
        let target = sandbox.project.join("queued.txt");
        let (mut terminal, mut requests, _server) = launch(&sandbox).await?;
        for (text, write, button, result, width) in [
            ("refuse this", "write:REFUSED", "0 deny", "DENIED_CLICK", 80),
            (
                "allow this",
                "write:REVIEWED",
                "7 once",
                "ALLOWED_CLICK",
                120,
            ),
        ] {
            terminal.resize(30, width)?;
            terminal.send(text.as_bytes())?;
            palette::draft(&mut terminal, text, &["↵ send"])?;
            palette::press(&mut terminal, KeyCode::Enter)?;
            next(&mut terminal, &mut requests, text, "fixture")?
                .send(Some(write))
                .unwrap();
            let review = [
                "Permission request",
                "queued.txt",
                "7 once (Alt+7)",
                "0 deny (Alt+0)",
            ];
            frame(&mut terminal, &review)?;
            click_text(&mut terminal, "queued.txt")?;
            terminal.send(b"draft held")?;
            palette::draft(&mut terminal, "draft held", &review)?;
            capture(&terminal, &format!("decision-{width}"))?;
            ensure!(!target.exists() && requests.is_empty());
            click_text(&mut terminal, button)?;
            let continuation = next(&mut terminal, &mut requests, text, "fixture")?;
            if width == 80 {
                ensure!(!target.exists());
            } else {
                assert_eq!(fs::read_to_string(&target)?, "REVIEWED");
            }
            continuation.send(Some(result)).unwrap();
            palette::draft(&mut terminal, "draft held", &[result, "↵ send"])?;
            for _ in 0.."draft held".len() {
                palette::press(&mut terminal, KeyCode::Backspace)?;
            }
            palette::draft(&mut terminal, "", &["↵ send"])?;
        }
        ensure!(requests.is_empty());
        quit(&mut terminal)
    })
    .await
}
