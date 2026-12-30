//! Read named chords once. Only gestures are data, never the operation a
//! binding performs. Check collisions including actions inherited by overlays.

use super::*;
use anyhow::{Context as _, Result, bail, ensure};
use std::collections::HashMap;

impl Chord {
    fn parse(value: &str) -> Result<Self> {
        let mut modifiers = KeyModifiers::NONE;
        let mut parts = value.split('+');
        let key = parts.next_back().unwrap_or_default();
        for part in parts {
            let modifier = match part.to_ascii_lowercase().as_str() {
                "ctrl" => KeyModifiers::CONTROL,
                "alt" => KeyModifiers::ALT,
                "shift" => KeyModifiers::SHIFT,
                _ => bail!("unknown modifier {part:?}"),
            };
            ensure!(!modifiers.contains(modifier), "duplicate modifier {part:?}");
            modifiers.insert(modifier);
        }
        let code = match key.to_ascii_lowercase().as_str() {
            "enter" => Enter,
            "esc" | "escape" => Esc,
            "space" => Char(' '),
            "tab" => Tab,
            "backtab" => BackTab,
            "backspace" => Backspace,
            "delete" => Delete,
            "up" => Up,
            "down" => Down,
            "left" => Left,
            "right" => Right,
            "pageup" => PageUp,
            "pagedown" => PageDown,
            "home" => Home,
            "end" => End,
            text if text.len() == 1 && text.as_bytes()[0].is_ascii_alphanumeric() => {
                Char(char::from(text.as_bytes()[0]))
            }
            name => {
                let number = name
                    .strip_prefix('f')
                    .filter(|digits| matches!(digits.len(), 1 | 2) && !digits.starts_with('0'))
                    .and_then(|digits| digits.parse::<u8>().ok());
                let Some(number @ 1..=12) = number else {
                    bail!("unknown key {key:?}");
                };
                F(number)
            }
        };
        let chord = Self::from(KeyEvent::new(code, modifiers));
        ensure!(
            !matches!(chord, Self(Char('i' | 'm'), KeyModifiers::CONTROL)),
            "Ctrl+I and Ctrl+M are indistinguishable from Tab and Enter on many terminals"
        );
        Ok(chord)
    }

    fn check(self, action: Action) -> Result<()> {
        use Action::*;
        let printable = matches!(self.0, Char(_))
            && !self.1.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        let context = BINDINGS[action as usize].context;
        if printable
            && (action == NoteClose
                || matches!(
                    context,
                    Context::Global
                        | Context::Composer
                        | Context::Navigation
                        | Context::Edit
                        | Context::Queued
                        | Context::Mention
                        | Context::Palette
                        | Context::Picker
                        | Context::Search
                        | Context::Recall
                        | Context::Question
                        | Context::Attachments
                        | Context::NoteEditField
                ))
        {
            bail!("{self} would intercept typing, use Ctrl, Alt or a non-printing key");
        }
        // Native Windows pastes can arrive as ordinary text and Enter keys.
        // Keep explicitly committed actions out of this path on every screen.
        if matches!(
            action,
            Answer | Clipboard | NoteConfirm | ReviewConfirm | AcceptDream
        ) || cfg!(windows) && matches!(action, Queue | AttachFile)
        {
            ensure!(
                matches!(self.0, F(_))
                    || self.1.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT),
                "choose a function key or a Ctrl or Alt shortcut for explicit confirmation"
            );
        }
        Ok(())
    }
}

impl Context {
    /// Contexts listed together can receive the same physical key. The
    /// remaining modal screens take ownership before the composer runs.
    fn overlaps(self, other: Self, action: Action) -> bool {
        use Context::*;
        (match self {
            Global => true,
            Composer | Edit | Navigation | Queued => {
                matches!(
                    other,
                    Composer | Edit | Navigation | Queued | Mention | Palette | Recall | Approval
                )
            }
            Review => matches!(other, Roster | Dreams | Versions | Profile),
            Note => {
                other == NoteEditField && matches!(action, Action::NoteConfirm | Action::NoteClose)
            }
            _ => false,
        }) || matches!(
            (other, action),
            (
                Selection,
                Action::CopyMode
                    | Action::Copy
                    | Action::Older
                    | Action::Newer
                    | Action::TogglePrompt
                    | Action::Latest
                    | Action::Editor
            ) | (Search, Action::Find | Action::Editor)
        ) || (action == Action::ClearSelection
            && matches!(other, Composer | Edit | Navigation | Queued))
    }
}

fn shadowed(left: Action, right: Action) -> bool {
    use Action::*;
    matches!(
        (left, right),
        (
            MoveUp,
            ScopeUp | PalettePrevious | MentionPrevious | RecallPrevious
        ) | (MoveDown, ScopeDown | PaletteNext | MentionNext | RecallNext)
            | (Older, MentionPageUp)
            | (Newer, MentionPageDown)
            | (Send, PaletteAccept | MentionInsert | RecallAccept)
            | (
                Cancel,
                PaletteClose | MentionClose | RecallClose | Deny | ClearSelection
            )
            | (Erase, RecallErase)
            | (History, RecallReverse)
    )
}

impl Keys {
    pub(super) fn configure(&mut self, text: &str) -> Result<()> {
        let document = toml::from_str::<toml::Table>(text).map_err(|error| {
            let line = error.span().map_or(1, |span| {
                1 + text.as_bytes()[..span.start.min(text.len())]
                    .iter()
                    .filter(|&&b| b == b'\n')
                    .count()
            });
            anyhow::anyhow!("invalid TOML on line {line} · {:?}", error.message())
        })?;
        let mut changes = vec![None; BINDINGS.len()];
        for (section, fields) in document {
            let &context = Context::ALL
                .iter()
                .find(|ctx| ctx.name() == section)
                .with_context(|| format!("unknown section {section:?}"))?;
            let table = fields
                .as_table()
                .with_context(|| format!("expected [{section}]"))?;
            for (name, value) in table {
                let &action = context
                    .actions()
                    .iter()
                    .find(|&&id| BINDINGS[id as usize].name == name)
                    .with_context(|| format!("unknown action {section}.{}", name.escape_debug()))?;
                let replacement = Replacement::parse(action, value)
                    .with_context(|| format!("{section}.{name}"))?;
                changes[action as usize] = replacement;
            }
        }
        let candidate = Self {
            configured: Some(changes.into()),
            source: self.source.clone(),
        };
        candidate.check_conflicts()?;
        *self = candidate;
        Ok(())
    }

    fn check_conflicts(&self) -> Result<()> {
        let mut owners = HashMap::<Chord, Vec<Action>>::new();
        for &context in Context::ALL {
            for &action in context.actions() {
                for &chord in self.chords(action) {
                    let list = owners.entry(chord).or_default();
                    for &other in list.iter() {
                        let previous = &BINDINGS[other as usize];
                        let prior = previous.context;
                        if prior == context
                            || prior.overlaps(context, other)
                            || context.overlaps(prior, action)
                        {
                            // A modal action may share its equivalent underlying
                            // gesture, like Up in a list and Up in the composer.
                            let default_queue = other == Action::DeleteWord
                                && action == Action::QueueDiscard
                                && previous.defaults.contains(&chord)
                                && BINDINGS[action as usize].defaults.contains(&chord);
                            ensure!(
                                default_queue || shadowed(other, action) || shadowed(action, other),
                                "{chord} conflicts between {}.{} and {}.{}",
                                prior.name(),
                                previous.name,
                                context.name(),
                                BINDINGS[action as usize].name
                            );
                        }
                    }
                    list.push(action);
                }
            }
        }
        Ok(())
    }
}

impl Replacement {
    fn parse(action: Action, value: &toml::Value) -> Result<Option<Self>> {
        let names = value.as_array().context("expected an array of key names")?;
        ensure!(
            (1..=4).contains(&names.len()),
            "provide one to four shortcuts"
        );
        let mut chords = Vec::with_capacity(names.len());
        for name in names {
            let name = name.as_str().context("expected a key name")?;
            let chord = Chord::parse(name)?;
            ensure!(!chords.contains(&chord), "duplicate shortcut {name:?}");
            chord.check(action)?;
            chords.push(chord);
        }
        if chords == BINDINGS[action as usize].defaults {
            return Ok(None);
        }
        ensure!(
            action != Action::Interrupt,
            "Ctrl+C is reserved and cannot be changed"
        );
        let first = chords[0].to_string();
        let all = chords
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("/");
        Ok(Some(Self { chords, first, all }))
    }
}
