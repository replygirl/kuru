//! One shared real terminal fixture, asserting completed lines rather than a canvas.
use super::*;
#[cfg(windows)]
use crossterm::event::{KeyCode, KeyModifiers};
use std::{fs, time::Duration};

fn config(sandbox: &Sandbox) -> std::path::PathBuf {
    config_path(sandbox)
        .with_file_name("config")
        .join("kuru/config.toml")
}

fn control(term: &mut Terminal, c: char) -> Result<()> {
    #[cfg(unix)]
    return term.send(&[c as u8 - b'a' + 1]);
    #[cfg(windows)]
    return term.committed_key(KeyCode::Char(c), KeyModifiers::CONTROL);
}

fn wire(term: &Terminal) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(&term.output)
}

fn wait_for(
    term: &mut Terminal,
    since: usize,
    words: &[&str],
    prompt: &str,
    timeout: Duration,
) -> Result<()> {
    let label = format!("plain output {words:?} and {prompt:?} after {since} bytes");
    #[cfg(unix)]
    return term.wait(&label, timeout, |term| {
        let data = String::from_utf8_lossy(&term.output[since..]);
        Ok(!data.is_empty()
            && words.iter().all(|word| data.contains(word))
            && term.screen().trim_end().ends_with(prompt))
    });
    // ConPTY is allowed to redraw cells when it serializes a console.
    #[cfg(windows)]
    return term.wait(&label, timeout, |term| {
        let screen = term.screen();
        term.output.len() > since
            && words.iter().all(|word| screen.contains(word))
            && screen.trim_end().ends_with(prompt)
    });
}

fn settled(term: &mut Terminal, since: usize, words: &[&str], prompt: &str) -> Result<usize> {
    wait_for(term, since, words, prompt, READY)?;
    Ok(term.output.len())
}

fn start(sandbox: &Sandbox, hints: &[(&str, &str)], args: &[&str], via: &str) -> Result<Terminal> {
    let mut term = spawn_chat(sandbox, false, hints, args)?;
    #[cfg(unix)]
    let timeout = sandbox.startup_timeout;
    #[cfg(windows)]
    let timeout = sandbox.startup;
    let banner = format!("Plain mode on via {via}.");
    wait_for(
        &mut term,
        0,
        &[&banner, "Ctrl+C cancels or quits."],
        "You>",
        timeout,
    )?;
    #[cfg(unix)]
    ensure!(
        wire(&term).starts_with(&banner),
        "unexpected startup {:?}",
        wire(&term)
    );
    Ok(term)
}

fn capture(term: &Terminal, label: &str) -> Result<()> {
    if let Some(dir) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
        fs::create_dir_all(&dir)?;
        fs::write(
            std::path::PathBuf::from(dir).join(format!("plain-{label}.txt")),
            term.screen(),
        )?;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_plain_quiet_dumb_terminal_preserves_draft_and_settled_rounds() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let (mut rx, _server) = scripted_provider(&sandbox, "").await?;
        let mut term = start(
            &sandbox,
            &[("KURU_PLAIN", "0"), ("TERM", "dumb"), ("NO_COLOR", "1")],
            &["--plain"],
            "--plain",
        )?;
        let mut pos = term.output.len();
        term.send(b"summary rounds\r")?;
        let first = next(&mut term, &mut rx, "summary rounds", "fixture")?;
        pos = settled(&mut term, pos, &["Work started"], "You>")?;
        term.send(b"later draft")?;
        pos = settled(&mut term, pos, &[], "draft")?;
        term.read_for(Duration::from_millis(600))?;
        ensure!(
            term.output.len() == pos,
            "a held request redrew {:?}",
            String::from_utf8_lossy(&term.output[pos..])
        );
        first.send(Some("inspect:list1")).unwrap();
        let second = next(&mut term, &mut rx, "summary rounds", "fixture")?;
        second.send(Some("BOTH_ROUNDS_DONE")).unwrap();
        pos = settled(
            &mut term,
            pos,
            &["BOTH_ROUNDS_DONE", "Speaker "],
            "You> later draft",
        )?;
        let raw = wire(&term);
        for hidden in [
            "PRIVATE_PEER_SUMMARY",
            "PRIVATE_NATIVE_BYTES",
            "reasoning-id",
            "result_id",
            "┌",
            "│",
        ] {
            ensure!(!raw.contains(hidden), "unexpected output {hidden}");
        }
        #[cfg(unix)]
        {
            ensure!(
                !raw.contains('\x1b'),
                "dumb terminal emitted controls {raw:?}"
            );
            for marker in [
                "Notice: Memory is ready",
                "Work started",
                "FIRST_VISIBLE_SUMMARY",
                "LAST_VISIBLE_SUMMARY",
                "Tool 1 by ",
                "Tool 1 outcome",
                "Result: ",
                "BOTH_ROUNDS_DONE",
            ] {
                ensure!(
                    raw.matches(marker).count() == 1,
                    "missing or repeated {marker:?} in {raw:?}"
                );
            }
            ensure!(raw.find("FIRST_VISIBLE_SUMMARY") < raw.find("LAST_VISIBLE_SUMMARY"));
        }
        capture(&term, "settled")?;
        term.send(b"\r")?;
        next(&mut term, &mut rx, "later draft", "fixture")?
            .send(Some("DRAFT_OK"))
            .unwrap();
        settled(&mut term, pos, &["DRAFT_OK"], "You>")?;
        quit(&mut term)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_plain_local_reviewer_decline_keeps_the_current_provider() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let (_rx, _server) = scripted_provider(&sandbox, "").await?;
        let mut term = start(&sandbox, &[("KURU_PLAIN", "1")], &[], "KURU_PLAIN")?;
        settled(&mut term, 0, &["/permissions local", "435 MiB"], "You>")?;
        let mut pos = term.output.len();
        term.send(b"/permissions local\r")?;
        pos = settled(
            &mut term,
            pos,
            &[
                "Hugging Face",
                "435 MiB",
                "1. Confirm this change",
                "2. Cancel",
            ],
            "Choice>",
        )?;
        capture(&term, "local")?;
        term.send(b"2\r")?;
        pos = settled(
            &mut term,
            pos,
            &["Local · download", "5. Back to review"],
            "Choice>",
        )?;
        term.send(b"5\r")?;
        pos = settled(
            &mut term,
            pos,
            &["Reviewer · Current provider", "6. Close"],
            "Choice>",
        )?;
        term.send(b"6\r")?;
        settled(&mut term, pos, &[], "You>")?;
        quit(&mut term)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_plain_numbers_are_independent_of_approval_and_send_keys() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let (mut rx, _server) = scripted_provider(&sandbox, "").await?;
        fs::write(
            config(&sandbox).with_file_name("keybindings.toml"),
            include_str!("../../../kuru-docs/public/keybindings.toml"),
        )?;
        let path = sandbox.project.join("queued.txt");
        let mut term = start(&sandbox, &[("KURU_PLAIN", "1")], &[], "KURU_PLAIN")?;
        term.resize(30, 80)?;
        let mut pos = term.output.len();
        for (allowed, text, action) in [
            (false, "refused", "write:NO"),
            (true, "allowed", "write:YES"),
        ] {
            term.send(text.as_bytes())?;
            control(&mut term, 't')?;
            let request = next(&mut term, &mut rx, text, "fixture")?;
            if !allowed {
                term.send(b"x")?;
                pos = settled(&mut term, pos, &[], "You> x")?;
            }
            request.send(Some(action)).unwrap();
            pos = settled(
                &mut term,
                pos,
                &[
                    "Tool approval",
                    "Exact grant scope",
                    "queued.txt",
                    "1. Allow once",
                    "4. Deny",
                ],
                "Choice>",
            )?;
            if !allowed {
                capture(&term, "approval")?;
                // The rest of an interrupted draft cannot approve this write.
                term.send(b"1\r")?;
                pos = settled(&mut term, pos, &["Line cleared"], "Choice>")?;
                ensure!(rx.is_empty() && !path.exists());
                term.send(b"7\r")?;
                pos = settled(&mut term, pos, &["Type a listed number"], "Choice>")?;
                ensure!(rx.is_empty() && !path.exists());
            }
            let number = if allowed { "1" } else { "4" };
            term.send(number.as_bytes())?;
            pos = settled(&mut term, pos, &[], number)?;
            ensure!(rx.is_empty() && !path.exists());
            term.send(b"\r")?;
            let after = next(&mut term, &mut rx, text, "fixture")?;
            if allowed {
                ensure!(fs::read_to_string(&path)? == "YES");
            } else {
                ensure!(!path.exists());
            }
            after
                .send(Some(if allowed { "GRANTED" } else { "DECLINED" }))
                .unwrap();
            pos = settled(
                &mut term,
                pos,
                &[if allowed { "GRANTED" } else { "DECLINED" }],
                if allowed { "You>" } else { "You> x" },
            )?;
            if !allowed {
                #[cfg(unix)]
                term.send(b"\x7f")?;
                #[cfg(windows)]
                term.committed_key(KeyCode::Backspace, KeyModifiers::NONE)?;
                pos = settled(&mut term, pos, &[], "You>")?;
            }
        }
        fs::create_dir_all(sandbox.project.join("src"))?;
        fs::write(
            sandbox.project.join("src/AGENTS.md"),
            "NEEDS_EXPLICIT_REVIEW",
        )?;
        fs::write(sandbox.project.join("src/inside.txt"), "READ_ONLY")?;
        term.send(b"nested")?;
        control(&mut term, 't')?;
        next(&mut term, &mut rx, "nested", "fixture")?
            .send(Some("read:nested"))
            .unwrap();
        pos = settled(
            &mut term,
            pos,
            &[
                "Project instruction review",
                &format!("src{}AGENTS.md", std::path::MAIN_SEPARATOR.escape_default()),
                "1. Trust once",
                "3. Deny",
            ],
            "Choice>",
        )?;
        ensure!(rx.is_empty());
        term.send(b"1\r")?;
        let updated = next_request(&mut term, &mut rx, "nested", "fixture")?;
        ensure!(updated.body.to_string().contains("NEEDS_EXPLICIT_REVIEW"));
        updated.finish.send(Some("NESTED_DONE")).unwrap();
        pos = settled(&mut term, pos, &["NESTED_DONE"], "You>")?;
        term.send(b"cancel")?;
        control(&mut term, 't')?;
        let _held = next(&mut term, &mut rx, "cancel", "fixture")?;
        control(&mut term, 'c')?;
        pos = settled(&mut term, pos, &["Cancelled", "Turn interrupted"], "You>")?;
        term.send(b"after stop")?;
        control(&mut term, 't')?;
        next(&mut term, &mut rx, "after stop", "fixture")?
            .send(Some("AFTER_STOP_OK"))
            .unwrap();
        settled(&mut term, pos, &["AFTER_STOP_OK"], "You>")?;
        #[cfg(unix)]
        assert_eq!(wire(&term).matches("Turn interrupted").count(), 1);
        #[cfg(windows)]
        assert_eq!(term.screen().matches("Turn interrupted").count(), 1);
        control(&mut term, 'c')?;
        finish(&mut term)
    })
    .await
}

pub(super) fn focus(term: &mut Terminal, gained: bool) -> Result<()> {
    #[cfg(unix)]
    return term.send(if gained { b"\x1b[I" } else { b"\x1b[O" });
    #[cfg(windows)]
    return term.focus(gained);
}

fn bells(term: &Terminal, n: usize) {
    assert_eq!(super::notifications::bell_count(term), n);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_plain_personal_notifications_need_new_unfocused_work() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let path = config(&sandbox);
        let settings = fs::read_to_string(&path)?;
        let (mut rx, _server) = scripted_provider(&sandbox, "[ui]\nplain=false").await?;
        let hints = [("TERM", "xterm-256color")];
        for (policy, count) in [("bell", 1), ("off", 0)] {
            fs::write(
                &path,
                format!("{settings}\n[ui]\nplain=true\nnotifications='{policy}'\n"),
            )?;
            let mut term = start(&sandbox, &hints, &[], "ui.plain in your user configuration")?;
            let mut pos = term.output.len();
            term.send(b"here\r")?;
            next(&mut term, &mut rx, "here", "fixture")?
                .send(Some("HERE_DONE"))
                .unwrap();
            pos = settled(&mut term, pos, &["HERE_DONE"], "You>")?;
            bells(&term, 0);
            term.send(b"away\r")?;
            let held = next(&mut term, &mut rx, "away", "fixture")?;
            focus(&mut term, false)?;
            term.send(b"~")?;
            pos = settled(&mut term, pos, &[], "~")?;
            held.send(Some("AWAY_DONE")).unwrap();
            pos = settled(&mut term, pos, &["AWAY_DONE"], "You> ~")?;
            bells(&term, count);
            #[cfg(unix)]
            term.send(b"\x7f")?;
            #[cfg(windows)]
            term.committed_key(KeyCode::Backspace, KeyModifiers::NONE)?;
            term.send(b"/retry\r")?;
            pos = settled(&mut term, pos, &["Stored result reused"], "You>")?;
            ensure!(rx.is_empty());
            bells(&term, count);
            term.send(b"review\r")?;
            next(&mut term, &mut rx, "review", "fixture")?
                .send(Some("write:NOSEND"))
                .unwrap();
            pos = settled(&mut term, pos, &["Tool approval"], "Choice>")?;
            bells(&term, count * 2);
            focus(&mut term, true)?;
            term.send(b"4\r")?;
            next(&mut term, &mut rx, "review", "fixture")?
                .send(Some("DENIED_DONE"))
                .unwrap();
            settled(&mut term, pos, &["DENIED_DONE"], "You>")?;
            bells(&term, count * 2);
            quit(&mut term)?;
            #[cfg(unix)]
            {
                let text = wire(&term);
                ensure!(
                    !text.contains("\x1b[?1049")
                        && !text.contains("\x1b[?1006")
                        && !text.contains("\x1b]2;")
                );
            }
        }
        Ok(())
    })
    .await
}

#[cfg(feature = "test-support")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_plain_voice_announces_changes_and_respects_the_personal_toggle() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let (mut rx, _server) = scripted_provider(&sandbox, "").await?;
        fs::write(
            config(&sandbox).with_file_name("keybindings.toml"),
            "composer.dictate=['Ctrl+T']",
        )?;
        let mut term = start(
            &sandbox,
            &[("KURU_TEST_VOICE", "draft")],
            &["--plain"],
            "--plain",
        )?;
        let mut pos = term.output.len();
        term.send(b"/voice local\r")?;
        pos = settled(&mut term, pos, &["Ctrl+T dictate"], "You>")?;
        term.send(b"/voice read on\r")?;
        pos = settled(&mut term, pos, &["Read aloud local"], "You>")?;
        control(&mut term, 't')?;
        pos = settled(&mut term, pos, &["Recording", "Ctrl+T finish"], "You>")?;
        control(&mut term, 't')?;
        pos = settled(&mut term, pos, &["Ctrl+T dictate"], "You> yes")?;
        ensure!(rx.is_empty());
        term.send(b" edited\r")?;
        next(&mut term, &mut rx, "yes edited", "fixture")?
            .send(Some("PUBLIC_VOICE_DONE"))
            .unwrap();
        pos = settled(&mut term, pos, &["PUBLIC_VOICE_DONE", "Esc stop"], "You>")?;
        capture(&term, "voice")?;
        // Plain mode normally translates Esc into the menu's cancel action.
        term.send(b"review\r")?;
        next(&mut term, &mut rx, "review", "fixture")?
            .send(Some("write:REFUSED"))
            .unwrap();
        pos = settled(&mut term, pos, &["Tool approval", "4. Deny"], "Choice>")?;
        palette::press(&mut term, crossterm::event::KeyCode::Esc)?;
        pos = settled(&mut term, pos, &["Voice stopped"], "Choice>")?;
        ensure!(rx.is_empty());
        term.send(b"4\r")?;
        next(&mut term, &mut rx, "review", "fixture")?
            .send(Some("DENIED_DONE"))
            .unwrap();
        settled(&mut term, pos, &["DENIED_DONE"], "You>")?;
        ensure!(!sandbox.project.join("queued.txt").exists());
        quit(&mut term)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_plain_pickers_resume_the_prompt_and_do_not_reconfigure_this_session() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let (mut rx, _server) = scripted_provider(&sandbox, "").await?;
        let mut term = start(&sandbox, &[("KURU_PLAIN", "1")], &[], "KURU_PLAIN")?;
        let mut pos = term.output.len();
        term.send(b"\r")?;
        pos = settled(
            &mut term,
            pos,
            &["1. Model", "2. Effort", "3. Framework"],
            "Choice>",
        )?;
        term.send(b"1\r")?;
        pos = settled(&mut term, pos, &["fixture", "later"], "Choice>")?;
        let screen = term.screen();
        let index = screen
            .lines()
            .find_map(|s| s.trim().strip_suffix(". later"))
            .context("later model not offered")?;
        term.send(format!("{index}\r").as_bytes())?;
        pos = settled(&mut term, pos, &["later"], "You>")?;
        term.send(b"chosen model\r")?;
        next(&mut term, &mut rx, "chosen model", "later")?
            .send(Some("LATER_MODEL"))
            .unwrap();
        pos = settled(&mut term, pos, &["LATER_MODEL"], "You>")?;
        term.send(b"/mode\r")?;
        pos = settled(
            &mut term,
            pos,
            &["Framework", "freudian", "dialogical"],
            "Choice>",
        )?;
        capture(&term, "frameworks")?;
        #[cfg(unix)]
        term.send(b"\x1b")?;
        #[cfg(windows)]
        term.committed_key(KeyCode::Esc, KeyModifiers::NONE)?;
        pos = settled(&mut term, pos, &[], "You>")?;
        term.send(b"/sessions\r")?;
        pos = settled(&mut term, pos, &["Sessions", "Filter options"], "Choice>")?;
        term.send(b"1\r")?;
        settled(
            &mut term,
            pos,
            &["Resume", "Rename", "Back to sessions"],
            "Choice>",
        )?;
        control(&mut term, 'c')?;
        finish(&mut term)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_plain_startup_keeps_repository_preferences_out_and_reviews_authority_first()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let (rx, _server) = scripted_provider(&sandbox, "ui.plain=true").await?;
        let project = sandbox.project.join(".kuru");
        fs::create_dir_all(&project)?;
        fs::write(project.join("config.toml"), "ui.plain=true\n")?;
        fs::write(project.join("config.local.toml"), "ui.plain=true\n")?;
        let mut ordinary = open_terminal(&sandbox, false, &[])?;
        ensure!(!wire(&ordinary).contains("Plain mode"));
        quit(&mut ordinary)?;
        let path = config(&sandbox);
        let settings = fs::read_to_string(&path)?;
        fs::write(&path, format!("{settings}\n[ui]\nplain=true\n"))?;
        let mut disabled = open_terminal(&sandbox, false, &[("KURU_PLAIN", "0")])?;
        ensure!(!wire(&disabled).contains("Plain mode"));
        quit(&mut disabled)?;
        fs::write(sandbox.project.join("AGENTS.md"), "PROJECT_AUTHORITY")?;
        let mut review = spawn_chat(&sandbox, false, &[], &["--plain"])?;
        wait_for(
            &mut review,
            0,
            &[
                "Plain mode on via --plain",
                "AGENTS.md",
                "1. Continue once",
                "3. Cancel",
            ],
            "Choice [3]:",
            READY,
        )?;
        ensure!(rx.is_empty());
        let pos = review.output.len();
        review.send(b"1\r")?;
        settled(&mut review, pos, &["Ctrl+C cancels or quits."], "You>")?;
        ensure!(rx.is_empty());
        quit(&mut review)?;
        let mut refused = spawn_chat(&sandbox, false, &[], &["--plain"])?;
        wait_for(
            &mut refused,
            0,
            &["AGENTS.md", "3. Cancel"],
            "Choice [3]:",
            READY,
        )?;
        refused.send(b"3\r")?;
        #[cfg(unix)]
        {
            let error = refused.wait_exit(EXIT).unwrap_err().to_string();
            ensure!(error.starts_with("child failed:"), "{error}");
            refused.assert_restored()?;
        }
        #[cfg(windows)]
        ensure!(
            refused.finish(EXIT)?["status"]
                .as_i64()
                .is_some_and(|status| status != 0)
        );
        ensure!(refused.screen().contains("workspace trust was not granted"));
        ensure!(rx.is_empty());
        Ok(())
    })
    .await
}
