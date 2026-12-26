//! Images are local draft state. Only the terminal can create a selection,
//! and the captured bytes never enter path completion or command parsing.
use super::*;
use kuru_connectors::images::{Attachments, PreparedImage};

#[derive(Debug, Clone, Default)]
pub(super) struct Draft {
    pub group: Attachments,
    pub panel: Option<Panel>,
    /// Only the local draft needs source labels, never the turn or admission.
    pub labels: Vec<String>,
    pub loading: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Panel {
    pub path: String,
    pub selected: usize,
    pub hint: Option<std::borrow::Cow<'static, str>>,
}

/// One submitted message with its images, kept until the session records it.
pub(super) struct Selection {
    pub text: String,
    pub group: Attachments,
    pub labels: Vec<String>,
}

pub(crate) struct Unsent {
    selection: Selection,
    pub(super) error: anyhow::Error,
}

// Neither draft text nor attachment labels belong in a debug dump.
impl std::fmt::Debug for Unsent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Unsent").finish_non_exhaustive()
    }
}

/// A recorded turn keeps its images for a retry. One that was refused earlier
/// left no copy, so hand them back with the message.
pub(super) async fn outcome(
    harness: &Harness,
    id: &str,
    images: Option<Selection>,
    result: Result<ControlledTurnOutput>,
) -> Result<DispatchOutcome> {
    match (result, images) {
        (Err(error), Some(selection)) if matches!(harness.turn_recorded(id).await, Ok(false)) => {
            Ok(DispatchOutcome::Unsent(Box::new(Unsent {
                selection,
                error,
            })))
        }
        (result, _) => result.map(DispatchOutcome::Turn),
    }
}

pub(super) enum Action {
    Pass,
    Render,
    Read(Source),
}

pub(super) enum Source {
    File(String),
    Clipboard,
}

impl Source {
    pub fn label(&self) -> String {
        match self {
            Self::File(path) => path
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or_default()
                .chars()
                .take(128)
                .collect(),
            Self::Clipboard => "Clipboard".into(),
        }
    }
}

pub(super) fn size(image: &PreparedImage) -> String {
    let (width, height) = image.dimensions();
    let (w, h) = image.original_dimensions();
    if (w, h) == (width, height) {
        format!("{width}×{height}")
    } else {
        format!("{w}×{h} → {width}×{height}")
    }
}

impl Panel {
    fn insert(&mut self, value: &str) {
        self.hint = if value.chars().any(char::is_control) || self.path.len() + value.len() > 4096 {
            Some("Enter one project path up to 4096 bytes".into())
        } else {
            self.path.push_str(value);
            None
        };
    }
}

impl Draft {
    pub fn selected(&self) -> bool {
        !self.group.items().is_empty()
    }

    fn event(&mut self, event: &TerminalEvent, keys: &bindings::Keys) -> Action {
        let Some(panel) = self.panel.as_mut() else {
            return Action::Pass;
        };
        let count = self.group.items().len();
        match event {
            TerminalEvent::Paste(text) => panel.insert(text),
            TerminalEvent::Mouse(_) => {}
            TerminalEvent::Key(key) if key.kind == KeyEventKind::Release => {}
            TerminalEvent::Key(key)
                if keys.lookup(KeyContext::Global, *key) != KeyAction::Unbound =>
            {
                if !keys.matches(KeyAction::Mouse, *key) {
                    self.panel = None;
                }
                return Action::Pass;
            }
            TerminalEvent::Key(key) => match keys.lookup(KeyContext::Attachments, *key) {
                KeyAction::ImageClose => self.panel = None,
                KeyAction::ImageErase => {
                    panel.path.pop();
                    panel.hint = None;
                }
                KeyAction::ImagePrevious => panel.selected = panel.selected.saturating_sub(1),
                KeyAction::ImageNext => {
                    panel.selected = (panel.selected + 1).min(count.saturating_sub(1))
                }
                KeyAction::ImageRemove if count > 0 => {
                    self.group.remove(panel.selected);
                    self.labels.remove(panel.selected);
                    panel.selected = panel.selected.min(count.saturating_sub(2));
                    panel.hint = Some("Image removed".into());
                }
                KeyAction::Clipboard if key.kind == KeyEventKind::Press => {
                    return Action::Read(Source::Clipboard);
                }
                KeyAction::AttachFile if key.kind == KeyEventKind::Press => {
                    if panel.path.trim().is_empty() {
                        panel.hint = Some(
                            legend!(keys,"Enter an image path or press ",ImageClose => "Esc"," to return"),
                        );
                    } else {
                        return Action::Read(Source::File(panel.path.clone()));
                    }
                }
                #[cfg(windows)]
                KeyAction::Unbound if key.code == KeyCode::Enter => {
                    panel.hint =
                        Some(legend!(keys,"Press ",AttachFile => "F9"," to attach the file"))
                }
                KeyAction::Unbound
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::ALT | KeyModifiers::CONTROL) =>
                {
                    if let KeyCode::Char(ch) = key.code {
                        panel.insert(ch.encode_utf8(&mut [0; 4]));
                    }
                }
                _ => {}
            },
            _ => return Action::Pass,
        }
        Action::Render
    }
}

impl View {
    pub(super) fn images_for_draft(&self) -> bool {
        self.saved_input.is_none() && self.images.selected()
    }

    pub(super) fn image_event(&mut self, event: &TerminalEvent) -> Action {
        if self.keys.pressed(KeyAction::Images, event)
            && self.idle_composer()
            && self.queue.len() == 0
        {
            self.memory_notice = None;
            self.images.panel = Some(Panel {
                selected: self.images.group.items().len().saturating_sub(1),
                ..Default::default()
            });
            return Action::Render;
        }
        self.images.event(event, &self.keys)
    }

    /// Images cannot be selected while a turn runs, so none are replaced.
    pub(super) fn return_unsent(&mut self, unsent: Unsent) {
        self.images.group = unsent.selection.group;
        self.images.labels = unsent.selection.labels;
        self.return_draft(unsent.selection.text);
        self.notify("Message not sent · text and images returned to draft");
    }

    pub(super) fn captured_image(&mut self, result: Result<PreparedImage>) {
        let label = self.images.loading.take().unwrap_or_default();
        self.completion_locked = true;
        self.status = "Ready".to_owned();
        let message = result.and_then(|image| {
            let dimensions = size(&image);
            self.images.group.push(image)?;
            self.images.labels.push(label);
            Ok(format!("Image attached · {dimensions}"))
        });
        self.notify(match message {
            Ok(text) => text,
            Err(error) if turn_was_cancelled(&error) => "Image selection cancelled".to_owned(),
            Err(error) => format!("Image not attached · {error}"),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> TerminalEvent {
        TerminalEvent::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[tokio::test]
    async fn draft_and_selections_survive_bad_paths_and_reject_command_reinterpretation() {
        kuru_memory::test_support::closing(async {
            let mut view = super::super::tests::fixture();
            view.insert("ordinary draft");
            let paste_image = key(KeyCode::F(2));
            assert!(matches!(view.image_event(&paste_image), Action::Pass));
            let open = TerminalEvent::Key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::ALT));
            assert!(matches!(view.image_event(&open), Action::Render));
            assert!(matches!(
                view.image_event(&paste_image),
                Action::Read(Source::Clipboard)
            ));
            let repeat = TerminalEvent::Key(KeyEvent::new_with_kind(
                KeyCode::F(2),
                KeyModifiers::NONE,
                KeyEventKind::Repeat,
            ));
            assert!(matches!(view.image_event(&repeat), Action::Render));
            assert!(!view.ready_for_input());
            assert!(matches!(
                view.image_event(&TerminalEvent::Paste("image\nsecond".into())),
                Action::Render
            ));
            assert!(matches!(
                view.image_event(&key(queue::EXPLICIT_SUBMIT)),
                Action::Render
            ));
            view.image_event(&TerminalEvent::Paste("image!".into()));
            view.image_event(&key(KeyCode::Backspace));
            #[cfg(windows)]
            assert!(matches!(
                view.image_event(&key(KeyCode::Enter)),
                Action::Render
            ));
            assert!(
                matches!(view.image_event(&key(queue::EXPLICIT_SUBMIT)),Action::Read(Source::File(path)) if path=="image")
            );
            view.images.panel = None;
            let image = PreparedImage::from_bytes(kuru_connectors::images::fixture_png(3, 2))
                .await
                .unwrap();
            view.captured_image(Ok(image.clone()));
            view.captured_image(Err(anyhow::anyhow!("bad image")));
            assert_eq!(view.input, "ordinary draft");
            assert_eq!(view.images.group.items().len(), 1);
            view.captured_image(Ok(image));
            view.image_event(&open);
            view.image_event(&key(KeyCode::Up));
            view.image_event(&key(KeyCode::Down));
            view.image_event(&key(KeyCode::Delete));
            assert_eq!(view.images.group.items().len(), 1);
            view.image_event(&key(KeyCode::Esc));
            assert!(view.ready_for_input());
            #[cfg(windows)]
            {
                assert!(
                    view.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
                        .is_none()
                );
                assert_eq!(view.input, "ordinary draft\n");
            }
            for content in ["!echo command", "/status", "  "] {
                view.input = content.into();
                view.cursor = content.len();
                assert!(view.submit_input().is_none());
                assert_eq!(view.input, content);
            }
            view.select_session("changed".into());
            assert!(!view.images.selected());
        })
        .await
    }
}
