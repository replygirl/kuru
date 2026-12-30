use super::{
    palette::{draft, press},
    *,
};
use crossterm::event::KeyCode;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_mentions_insert_a_fuzzy_path_and_dismiss_without_cancelling() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        std::fs::create_dir(sandbox.project.join("src"))?;
        std::fs::write(
            sandbox.project.join("src/river_bank.rs"),
            "MENTION_PRIVATE_BODY",
        )?;
        std::fs::write(sandbox.project.join(".gitignore"), "blindspot\n")?;
        std::fs::write(sandbox.project.join("blindspot"), "MENTION_PRIVATE_BODY")?;
        std::fs::write(sandbox.project.join("auth.json"), "MENTION_PRIVATE_BODY")?;
        let (mut terminal, mut requests, _server) = launch(&sandbox).await?;
        terminal.send(b"check @rvbk")?;
        draft(
            &mut terminal,
            "check @rvbk",
            &["F10 ignored off", "omitted", "› file src/river_bank.rs"],
        )?;
        press(&mut terminal, KeyCode::Enter)?;
        let prompt = "check src/river_bank.rs";
        draft(&mut terminal, prompt, &["↵ send"])?;
        ensure!(requests.is_empty(), "selecting a path submitted a turn");
        press(&mut terminal, KeyCode::Enter)?;
        let held = next(&mut terminal, &mut requests, prompt, "fixture")?;
        frame(&mut terminal, &["F9 queue"])?;
        terminal.send(b"@bldspt")?;
        draft(&mut terminal, "@bldspt", &["No match", "ignored off"])?;
        press(&mut terminal, KeyCode::F(10))?;
        draft(
            &mut terminal,
            "@bldspt",
            &["ignored on", "› file blindspot"],
        )?;
        press(&mut terminal, KeyCode::Esc)?;
        draft(&mut terminal, "@bldspt", &["F9 queue", "esc cancel"])?;
        held.send(Some("still working"))
            .map_err(|_| anyhow::anyhow!("picker cancelled a turn"))?;
        draft(&mut terminal, "@bldspt", &["still working", "↵ send"])?;
        for _ in 0.."@bldspt".len() {
            press(&mut terminal, KeyCode::Backspace)?;
        }
        frame(&mut terminal, &["↵ send"])?;
        // ConPTY delivers a paste as committed characters, with no marker
        // that would distinguish the trigger from a typed one.
        #[cfg(unix)]
        terminal.send(b"\x1b[200~literal @rvbk\x1b[201~")?;
        #[cfg(windows)]
        {
            terminal.send(b"literal @rvbk")?;
            draft(
                &mut terminal,
                "literal @rvbk",
                &["› file src/river_bank.rs"],
            )?;
            press(&mut terminal, KeyCode::Esc)?;
        }
        draft(&mut terminal, "literal @rvbk", &["↵ send"])?;
        ensure!(!terminal.screen().contains("F10 ignored"));
        press(&mut terminal, KeyCode::Enter)?;
        next(&mut terminal, &mut requests, "literal @rvbk", "fixture")?
            .send(Some("literal received"))
            .unwrap();
        frame(&mut terminal, &["literal received", "↵ send"])?;
        terminal.send(b"check @rvbk")?;
        draft(
            &mut terminal,
            "check @rvbk",
            &["F10 ignored off", "› file src/river_bank.rs"],
        )?;
        super::super::mouse::click_text(&mut terminal, "F10 ignored off")?;
        draft(
            &mut terminal,
            "check @rvbk",
            &["ignored on", "› file src/river_bank.rs"],
        )?;
        super::super::mouse::click_text(&mut terminal, "file src/river_bank.rs")?;
        draft(&mut terminal, prompt, &["↵ send"])?;
        ensure!(
            requests.is_empty(),
            "a click on a file should only insert its name"
        );
        press(&mut terminal, KeyCode::Enter)?;
        next(&mut terminal, &mut requests, prompt, "fixture")?
            .send(Some("clicked path received"))
            .unwrap();
        frame(&mut terminal, &["clicked path received", "↵ send"])?;
        quit(&mut terminal)
    })
    .await
}
