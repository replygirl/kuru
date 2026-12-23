//! A real foreground editor in the CLI's controlling terminal.
use super::*;
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

fn executable(path: &Path, source: &str) -> Result<()> {
    fs::write(path, source)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn cleaned(sandbox: &Sandbox) -> Result<()> {
    for entry in fs::read_dir(&sandbox.data)? {
        ensure!(!entry?.file_name().to_string_lossy().starts_with("draft-"));
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_editor_receives_literal_paste_and_gives_back_interrupted_input() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        let provider = editing::Provider::start(&sandbox).await?;
        let editor = sandbox.root.path().join("my editor");
        let captured = sandbox.root.path().join("received");
        executable(
            &editor,
            r#"#!/bin/sh
set -eu
[ -t 0 ] && [ -t 1 ] && [ "$1" = "two words" ] || exit 42
[ "$PWD" != "$PROJECT" ] || exit 43
cat "$2" > "$CAPTURE"
stty -echo
printf x >> "$CAPTURE.seq"
printf 'EDITOR_READY_%s\n' "$(cat "$CAPTURE.seq")"
IFS= read -r action
printf 'changed first\r\nedited second' > "$2"
case "$action" in
  write) exit 0 ;;
  *) exit 44 ;;
esac
"#,
        )?;
        let mut command = provider.command(&sandbox);
        command
            .env("VISUAL", format!(r#""{}" "two words""#, editor.display()))
            .env("EDITOR", "/definitely/missing/editor")
            .env("CAPTURE", &captured)
            .env("PROJECT", &sandbox.project);
        let mut terminal = Terminal::spawn(command, 30, 110)?;
        terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
        mouse::toggle_capture(&mut terminal)?;
        terminal.wait_composer_frame(&["Mouse released"], READY_TIMEOUT)?;
        let pasted = "中🙂\n".repeat(230);
        terminal.send(format!("before\x1b[200~{pasted}\x1b[201~after").as_bytes())?;
        terminal.wait_composer_frame(&["before[paste ·", "after"], READY_TIMEOUT)?;
        // Leaving the alternate screen also brings back prior editor output.
        for (marker, action) in [
            ("x", b"fail\r".as_slice()),
            ("xx", b"\x03"),
            ("xxx", b"write\rleaked"),
        ] {
            terminal.send(b"\x0f")?;
            terminal.wait_text(&[&format!("EDITOR_READY_{marker}")], &["↵ send"])?;
            if action.starts_with(b"fail") {
                terminal.resize(29, 102)?;
            }
            ensure!(
                fs::read_to_string(&captured)? == format!("before{pasted}after"),
                "draft changed on attempt {marker}"
            );
            terminal.send(action)?;
            if action.starts_with(b"write") {
                terminal.wait_composer_frame(
                    &[
                        "VISUAL · draft updated",
                        "changed first",
                        "edited second",
                        "↵ send",
                    ],
                    READY_TIMEOUT,
                )?;
                ensure!(!terminal.screen().contains("leaked"));
            } else {
                terminal.wait_composer_frame(
                    &[
                        "Editor failed or interrupted",
                        "before[paste ·",
                        "after",
                        "↵ send",
                    ],
                    READY_TIMEOUT,
                )?;
            }
            cleaned(&sandbox)?;
            ensure!(terminal.screen().contains("Mouse released"));
            ensure!(terminal.frame().mouse_protocol_mode() == vt100::MouseProtocolMode::None);
            ensure!(provider.requests.lock().unwrap().is_empty());
        }
        terminal.send(b" OK")?;
        terminal.wait_composer_frame(&["edited second OK"], READY_TIMEOUT)?;
        terminal.send(b"\x03")?;
        terminal.wait_exit(EXIT_TIMEOUT)?;
        terminal.assert_restored()?;
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn real_pty_editor_default_and_missing_program_restore_the_composer() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await?;
        executable(
            &sandbox.root.path().join("nano"),
            "#!/bin/sh\nprintf fallback > \"$1\"\n",
        )?;
        for missing in [false, true] {
            let mut command = sandbox.command("demo");
            command
                .env_remove("VISUAL")
                .env_remove("EDITOR")
                .env("KURU_REDUCED_MOTION", "1")
                .env(
                    "PATH",
                    std::env::join_paths([
                        sandbox.root.path(),
                        Path::new("/usr/bin"),
                        Path::new("/bin"),
                    ])?,
                );
            if missing {
                command.env("EDITOR", "/definitely/no/editor");
            }
            let mut terminal = Terminal::spawn(command, 24, 80)?;
            terminal.wait_composer_frame(&["↵ send"], sandbox.startup_timeout)?;
            terminal.send(b"original\x0f")?;
            if missing {
                terminal.wait_composer_frame(
                    &["Editor launch or handoff failed", "original"],
                    READY_TIMEOUT,
                )?;
            } else {
                terminal
                    .wait_composer_frame(&["nano · draft updated", "fallback"], READY_TIMEOUT)?;
            }
            cleaned(&sandbox)?;
            terminal.send(b" OK")?;
            terminal.wait_composer_frame(&[" OK"], READY_TIMEOUT)?;
            terminal.send(b"\x03")?;
            terminal.wait_exit(EXIT_TIMEOUT)?;
            terminal.assert_restored()?;
        }
        Ok(())
    })
    .await
}
