use std::{borrow::Cow, collections::BTreeMap};

use kuru_core::{ContentBlock, Message};
use kuru_memory::{PublicTurnKind, PublicTurnSettlement};
use kuru_runtime::INTERRUPTION_ROLE;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use super::*;

pub(super) fn unsafe_control(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn plain(text: &str) -> Cow<'_, str> {
    let unsafe_char = |c| c != '\n' && c != '\t' && unsafe_control(c);
    if text.contains(unsafe_char) {
        Cow::Owned(text.replace("\r\n", "\n").replace(unsafe_char, "�"))
    } else {
        Cow::Borrowed(text)
    }
}

// Every dynamic string is a text node. No HTML attributes, links, markup or
// resources ever come from a session.
fn escape(text: &str) -> Cow<'_, str> {
    if text.contains(['&', '<', '>']) {
        Cow::Owned(
            text.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;"),
        )
    } else {
        Cow::Borrowed(text)
    }
}

pub(super) struct Document<'a> {
    output: BufWriter<&'a mut (dyn Write + Send)>,
    digest: Sha256,
    names: BTreeMap<String, String>,
    numbers: BTreeMap<String, usize>,
    preview: bool,
    passages: usize,
    outside_dates: usize,
    omitted_blocks: usize,
    notes: usize,
}

impl<'a> Document<'a> {
    pub(super) fn new(
        output: &'a mut (dyn Write + Send),
        selection: &Selection,
        path: &Path,
        names: BTreeMap<String, String>,
        local_user: &str,
    ) -> Result<Self> {
        let mut digest = Sha256::new();
        digest.update(b"kuru.share.v2\0");
        digest.update(local_user.as_bytes());
        digest.update([0]);
        digest.update(selection.session.as_bytes());
        digest.update([0]);
        digest.update(path.as_os_str().as_encoded_bytes());
        digest.update([0]);
        let mut doc = Self {
            output: BufWriter::new(output),
            digest,
            names,
            numbers: BTreeMap::new(),
            preview: selection.confirm.is_none(),
            passages: 0,
            outside_dates: 0,
            omitted_blocks: 0,
            notes: 0,
        };
        doc.html(include_str!("opening.html"))?;
        if doc.preview {
            writeln!(
                doc.output,
                "Kuru · Selected conversation\n\nConversation\nUse --omit ID to leave out a passage."
            )?;
        }
        Ok(doc)
    }

    fn html(&mut self, text: &str) -> Result<()> {
        self.digest.update(text.as_bytes());
        if !self.preview {
            self.output.write_all(text.as_bytes())?;
        }
        Ok(())
    }

    // Assign local numbers only on inclusion. Two names may be identical,
    // and a private or omitted actor must not affect the numbering.
    fn name(&mut self, id: &str, recorded: Option<&str>) -> String {
        if let Some(name) = self.names.get(id) {
            let next = self.numbers.len() + 1;
            let number = self.numbers.entry(id.into()).or_insert(next);
            return format!("{name} · {number}");
        }
        recorded.map_or_else(|| id.into(), |name| format!("{name} ({id})"))
    }

    fn passage(&mut self, author: &str, when: &str, text: &str) -> Result<()> {
        let author = author.replace(unsafe_control, "�");
        let text = plain(text);
        if self.preview {
            writeln!(self.output, "{author} · {when}")?;
            for line in text.split('\n') {
                writeln!(self.output, "  │ {line}")?;
            }
        }
        self.html(&format!(
            "<article><h3>{} · <span>{}</span></h3><p dir=\"auto\">",
            escape(&author),
            escape(when)
        ))?;
        // Even a full-size record of ampersands expands only one chunk at a time.
        let mut remaining = text.as_ref();
        while !remaining.is_empty() {
            let (chunk, rest) = remaining.split_at(remaining.floor_char_boundary(16 * 1024));
            self.html(&escape(chunk))?;
            remaining = rest;
        }
        self.html("</p></article>\n")
    }

    pub(super) fn conversation(
        &mut self,
        spool: &mut File,
        selection: &Selection,
        omit: &mut BTreeSet<&str>,
    ) -> Result<()> {
        let mut interrupted = BTreeMap::new();
        chronological(spool, |entry| {
            let (node, time) = match &entry {
                PublicTranscriptEntry::Turn { record } => {
                    if record.kind == PublicTurnKind::ShellEvidence {
                        self.omitted_blocks += 1;
                        return Ok(());
                    }
                    if record.settlement == PublicTurnSettlement::Interrupted
                        && let Some(time) = record.admitted_at_unix_ms
                    {
                        interrupted.insert(record.node_id.clone(), time);
                    }
                    let time = record
                        .admitted_at_unix_ms
                        .or_else(|| interrupted.remove(record.continuation_of_node_id.as_deref()?));
                    (record.node_id.clone(), time)
                }
                PublicTranscriptEntry::Legacy { sequence, .. } => {
                    (format!("legacy-{sequence}"), None)
                }
            };
            let time = time
                .map(|ms| OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000))
                .transpose()?;
            if selection
                .from
                .is_some_and(|d| time.is_none_or(|t| t.date() < d))
                || selection
                    .through
                    .is_some_and(|d| time.is_none_or(|t| t.date() > d))
            {
                self.outside_dates += 1;
                return Ok(());
            }
            let when = time.map_or_else(
                || "Undated".into(),
                |t| {
                    format!(
                        "{} · {:02}:{:02}:{:02}.{:03} UTC",
                        t.date(),
                        t.hour(),
                        t.minute(),
                        t.second(),
                        t.millisecond()
                    )
                },
            );
            let mut slot = 0;
            let skipped = project(entry, |author, text| {
                slot += 1;
                let id = format!("{node}.{slot}");
                if !omit.remove(id.as_str()) {
                    self.passages += 1;
                    if self.preview {
                        writeln!(self.output, "\n[{id}]")?;
                    }
                    let label;
                    let author = match author {
                        Author::Label(label) => label,
                        Author::Speaker(id, recorded) => {
                            label = format!("Kuru · {}", self.name(id, recorded));
                            &label
                        }
                    };
                    self.passage(author, &when, text)?;
                }
                Ok(())
            })?;
            self.omitted_blocks += skipped;
            Ok(())
        })?;
        ensure!(
            omit.is_empty(),
            "a passage to omit is missing from this date range or session"
        );
        if self.passages == 0 {
            self.description("No conversation passages selected.")?;
        }
        Ok(())
    }

    pub(super) fn note(
        &mut self,
        owner: &str,
        sequence: i64,
        relationship: bool,
        text: &str,
    ) -> Result<()> {
        if self.notes == 0 {
            self.html("</section><section><h2>Selected notes</h2>\n")?;
            if self.preview {
                writeln!(self.output, "\nSelected notes")?;
            }
        }
        self.notes += 1;
        let kind = if relationship { "relationship" } else { "part" };
        let owner = self.name(owner, None);
        self.passage(
            &format!("Written by Kuru {kind} {owner}"),
            &format!("Note {sequence}"),
            text,
        )
    }

    fn description(&mut self, line: &str) -> Result<()> {
        if self.preview {
            writeln!(self.output, "{line}")?;
        }
        self.html(&format!("<p>{}</p>\n", escape(line)))
    }

    pub(super) fn finish(mut self, selection: &Selection, revision: &str) -> Result<String> {
        ensure!(
            self.passages + self.notes > 0,
            "no passages or notes were selected"
        );
        self.html("</section><footer><h2>About this selection</h2>\n")?;
        if self.preview {
            writeln!(self.output, "\nAbout this selection")?;
        }
        self.description(&format!(
            "One public conversation. Passages included — {}. Passages left out by request — {}. \
             Project notes selected individually — {}. No text or note was shortened.",
            self.passages,
            selection.omit.len(),
            self.notes
        ))?;
        self.description("Times show when a turn began, including for later replies. Older messages without a known time are undated.")?;
        self.description("Numbered speakers and note authors use their names or relationship types at this revision. The same number identifies the same author here. Otherwise the recorded name or ID is shown when known.")?;
        if selection.from.is_some() || selection.through.is_some() {
            self.description(&format!(
                "Conversation dates in UTC, inclusive. From {} through {}. \
                 Records outside these dates or undated — {}. Dates do not filter notes.",
                selection
                    .from
                    .map_or_else(|| "the earliest date".into(), |d| d.to_string()),
                selection
                    .through
                    .map_or_else(|| "the latest date".into(), |d| d.to_string()),
                self.outside_dates
            ))?;
        }
        self.description(&format!(
            "Attachments, non-text blocks and command records left out — {}. \
             Control characters that could change the display are replaced.",
            self.omitted_blocks
        ))?;
        self.description("Excludes pending work, private histories, internal reasoning, reports, mode records, withheld material, other notes and unpromoted changes.")?;
        self.description("Kuru's parts and relationships are computational interpretations. Their words carry no clinical assessment or diagnosis.")?;
        self.description(&format!("Committed revision {revision}"))?;
        self.html("</footer></main></html>\n")?;
        self.output.flush()?;
        Ok(self
            .digest
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect())
    }
}

#[derive(Clone, Copy)]
enum Author<'a> {
    Label(&'a str),
    Speaker(&'a str, Option<&'a str>),
}

fn project(
    entry: PublicTranscriptEntry,
    mut emit: impl FnMut(Author<'_>, &str) -> Result<()>,
) -> Result<usize> {
    let mut skipped = 0;
    let mut visit = |message: Message,
                     speaker: Option<&str>,
                     recorded: Option<&str>,
                     origin: Option<&str>|
     -> Result<()> {
        let author = match (message.role.as_str(), speaker) {
            ("user", _) => Author::Label(origin.unwrap_or("Person")),
            (INTERRUPTION_ROLE, _) | ("assistant", Some(INTERRUPTION_ROLE)) => {
                Author::Label("Kuru notice")
            }
            ("assistant", Some(id)) => Author::Speaker(id, recorded),
            ("assistant", None) => Author::Label("Kuru · Speaker unknown"),
            _ => {
                skipped += 1;
                return Ok(());
            }
        };
        for block in message.blocks {
            if let ContentBlock::Text { text } = block {
                emit(author, &text)?;
            } else {
                skipped += 1;
            }
        }
        Ok(())
    };
    match entry {
        PublicTranscriptEntry::Legacy { message, .. } => visit(message, None, None, None)?,
        PublicTranscriptEntry::Turn { mut record } => {
            if let Some(user) = record.user_entry {
                let origin = record.channel_source.map(|source| {
                    let label = if source.scheduled {
                        "Scheduled check-in"
                    } else {
                        "Person"
                    };
                    format!("{label} via {}", source.channel)
                });
                visit(user, None, None, origin.as_deref())?;
            }
            let mut terminal = record.terminal_entries.into_iter();
            for index in 0..=terminal.len() {
                if let Some(group) = record
                    .added_inputs
                    .take_if(|g| usize::from(g.after_terminal_entries) == index)
                {
                    for input in group.entries {
                        if let Some(question) = input.question {
                            let prompt = if input.text.is_empty() {
                                format!("{}\n[Dismissed]", question.prompt)
                            } else {
                                question.prompt
                            };
                            visit(
                                Message::text("assistant", prompt),
                                Some(&question.actor),
                                Some(&question.name),
                                None,
                            )?;
                        }
                        if !input.text.is_empty() {
                            visit(Message::text("user", input.text), None, None, None)?;
                        }
                    }
                }
                if let Some(message) = terminal.next() {
                    visit(message, record.speaker_id.as_deref(), None, None)?;
                }
            }
            ensure!(
                record.added_inputs.is_none(),
                "invalid public input position"
            );
        }
    }
    Ok(skipped)
}
