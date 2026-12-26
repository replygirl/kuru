//! Raw mode keeps Enter and cancellation in the existing command loop.
//! Limit echo to one physical line. Backspace, space and carriage return
//! suffice, even when cursor addressing and erase commands do not exist.
use super::*;

#[derive(Default)]
pub(super) struct Prompt {
    pub label: &'static str,
    pub value: String,
    pub cursor: usize,
}

impl Prompt {
    pub(super) fn tail(label: &'static str, value: String) -> Self {
        let cursor = value.len();
        Self {
            label,
            value,
            cursor,
        }
    }

    fn clipped(self, columns: usize) -> (String, usize) {
        let width = columns.saturating_sub(1).max(1);
        let mut text = if self.label.width() < width {
            self.label.to_owned()
        } else {
            String::new()
        };
        let mut available = width - text.width();
        let caret = self
            .value
            .floor_char_boundary(self.cursor.min(self.value.len()));
        // Only walk as far back as fits. A large compact paste remains a chip.
        let mut cell = String::new();
        let mut fits = |g: &str| {
            cell.clear();
            if g.contains('\n') {
                cell.push_str("\\n");
            } else {
                literal(&mut cell, g);
            }
            let size = cell.width();
            if size > available {
                return false;
            }
            available -= size;
            true
        };
        let mut start = caret;
        for g in self.value[..caret].graphemes(true).rev() {
            if !fits(g) {
                break;
            }
            start -= g.len();
        }
        let mut end = caret;
        for g in self.value[caret..].graphemes(true) {
            if !fits(g) {
                break;
            }
            end += g.len();
        }
        literal(&mut text, &self.value[start..caret].replace('\n', "\\n"));
        let cursor = text.len();
        literal(&mut text, &self.value[caret..end].replace('\n', "\\n"));
        (text, cursor)
    }
}

pub(super) struct Echo {
    text: String,
    cursor: usize,
    pub columns: usize,
}

impl Default for Echo {
    fn default() -> Self {
        Self {
            text: String::new(),
            cursor: 0,
            columns: 80,
        }
    }
}

impl Echo {
    pub(super) fn open() -> Self {
        Self {
            columns: crossterm::terminal::window_size()
                .map_or(80, |size| usize::from(size.columns)),
            ..Self::default()
        }
    }
    fn clear(&mut self, buffer: &mut String) {
        if !self.text.is_empty() {
            buffer.push('\r');
            buffer.extend(std::iter::repeat_n(' ', self.text.width()));
            buffer.push('\r');
            self.text.clear();
            self.cursor = 0;
        }
    }

    pub(super) fn finish(&mut self, output: &mut impl io::Write) -> io::Result<()> {
        self.print(output, "", None)
    }

    pub(super) fn print(
        &mut self,
        output: &mut impl io::Write,
        lines: &str,
        prompt: Option<Prompt>,
    ) -> io::Result<()> {
        let mut bytes = String::new();
        if !lines.is_empty() || prompt.is_none() {
            self.clear(&mut bytes);
            bytes.push_str(lines);
        }
        if let Some(prompt) = prompt {
            let (text, cursor) = prompt.clipped(self.columns);
            if self.text == text {
                if cursor < self.cursor {
                    bytes.extend(std::iter::repeat_n(
                        '\x08',
                        text[cursor..self.cursor].width(),
                    ));
                } else {
                    bytes.push_str(&text[self.cursor..cursor]);
                }
            } else {
                // Echo the changed suffix only. Typing at the end (the common
                // case) emits exactly the new character.
                let mut keep = 0;
                for (a, b) in self.text[..self.cursor]
                    .graphemes(true)
                    .zip(text[..cursor].graphemes(true))
                {
                    if a != b {
                        break;
                    }
                    keep += a.len();
                }
                let erase = self.text[keep..]
                    .width()
                    .saturating_sub(text[keep..].width());
                bytes.extend(std::iter::repeat_n(
                    '\x08',
                    self.text[keep..self.cursor].width(),
                ));
                bytes.push_str(&text[keep..]);
                bytes.extend(std::iter::repeat_n(' ', erase));
                bytes.extend(std::iter::repeat_n('\x08', text[cursor..].width() + erase));
                self.text = text;
            }
            self.cursor = cursor;
        }
        if !bytes.is_empty() {
            output.write_all(bytes.as_bytes())?;
            output.flush()?;
        }
        Ok(())
    }
}
