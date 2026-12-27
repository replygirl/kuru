//! The terminal runs in its own process with a deterministic image source.
//! Native desktop transfers are exercised separately in kuru-platform.
use super::super::palette::draft as draft_frame;
use super::*;
#[cfg(windows)]
use crossterm::event::{KeyCode, KeyModifiers};
use kuru_connectors::images::{PreparedImage, fixture_clipboard, fixture_png};
use kuru_core::{ContentBlock, ContextEstimate};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Pixels;

pub(super) fn private_source() -> Arc<dyn Provider> {
    static ATTEMPT: AtomicUsize = AtomicUsize::new(0);
    fixture_clipboard(|| match ATTEMPT.fetch_add(1, Ordering::Relaxed) {
        1 => Some(fixture_png(3, 2)),
        2 => Some(fixture_png(4096, 4)),
        _ => None,
    });
    Arc::new(Pixels)
}

#[async_trait::async_trait]
impl Provider for Pixels {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn estimate_context(&self, request: &CompletionRequest) -> Result<ContextEstimate> {
        kuru_connectors::estimate_subscription_fixture(request)
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let expected = PreparedImage::from_bytes(fixture_png(4096, 4))
            .await?
            .block();
        let images: Vec<_> = request
            .messages
            .iter()
            .flat_map(|message| &message.blocks)
            .filter(|block| matches!(block, ContentBlock::Image { .. }))
            .collect();
        ensure!(images == [&expected], "missing or unreviewed pixels");
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            "REVIEWED_PIXELS",
            vec![],
            2,
            1,
        )))
        .await
    }
}

fn panel_frame(terminal: &mut Terminal, words: &[&str]) -> Result<()> {
    #[cfg(unix)]
    return frame(terminal, words);
    #[cfg(windows)]
    {
        terminal.text(words, super::super::READY)?;
        terminal.composer("Path › ")
    }
}

fn panel(terminal: &mut Terminal, count: u8) -> Result<()> {
    #[cfg(unix)]
    terminal.send(b"\x1bi")?;
    #[cfg(windows)]
    terminal.committed_key(KeyCode::Char('i'), KeyModifiers::ALT)?;
    panel_frame(
        terminal,
        &[
            "Attach image",
            "F2 paste image",
            &format!("{count} selected"),
        ],
    )
}

fn paste(terminal: &mut Terminal) -> Result<()> {
    panel(terminal, 0)?;
    #[cfg(unix)]
    return terminal.send(b"\x1bOQ");
    #[cfg(windows)]
    return terminal.committed_key(KeyCode::F(2), KeyModifiers::NONE);
}

#[tokio::test]
async fn native_clipboard_uses_only_the_explicit_reviewed_selection() -> Result<()> {
    test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let cache = test_support::warmed_cache_dir().await?;
        let sandbox = Sandbox::with_cache(&cache)?;
        let mut terminal = launch(&sandbox, &cache, Example::Clipboard)?;
        let draft = "Describe picture";
        terminal.send(draft.as_bytes())?;
        draft_frame(&mut terminal, draft, &["Alt+I images"])?;
        paste(&mut terminal)?;
        draft_frame(&mut terminal, draft, &["Attach by path", "0 turns"])?;
        paste(&mut terminal)?;
        draft_frame(&mut terminal, draft, &["Images 1", "3×2"])?;
        panel(&mut terminal, 1)?;
        panel_frame(&mut terminal, &["Clipboard", "3×2", "Delete remove"])?;
        if let Some(dir) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
            std::fs::create_dir_all(&dir)?;
            std::fs::write(
                PathBuf::from(dir).join("clipboard-80.txt"),
                terminal.screen(),
            )?;
        }
        #[cfg(unix)]
        terminal.send(b"\x1b[3~")?;
        #[cfg(windows)]
        terminal.committed_key(KeyCode::Delete, KeyModifiers::NONE)?;
        panel_frame(&mut terminal, &["0 selected", "Image removed"])?;
        #[cfg(unix)]
        terminal.send(b"\x1b")?;
        #[cfg(windows)]
        terminal.committed_key(KeyCode::Esc, KeyModifiers::NONE)?;
        draft_frame(&mut terminal, draft, &["Alt+I images"])?;
        paste(&mut terminal)?;
        draft_frame(&mut terminal, draft, &["4096×4 → 2048×2"])?;
        #[cfg(unix)]
        terminal.send(b"\r")?;
        #[cfg(windows)]
        terminal.committed_key(KeyCode::F(9), KeyModifiers::NONE)?;
        frame(
            &mut terminal,
            &["[image: image/png]", "REVIEWED_PIXELS", "1 turn", "↵ send"],
        )?;
        ensure!(!String::from_utf8_lossy(&terminal.output).contains("iVBOR"));
        terminal.send(b"/quit\r")?;
        finish(&mut terminal)
    })
    .await
}
