//! Display-only comparisons of fully redacted, checked receipt snapshots.

use std::{
    collections::BTreeSet,
    fmt::Write,
    ops::Range,
    time::{Duration, Instant},
};

use similar::{Algorithm, DiffTag, capture_diff_slices_deadline, group_diff_ops};
use unicode_segmentation::UnicodeSegmentation;

use super::{CheckpointDiff, DIFF_NO_NEWLINE, MAX_DIFF_OUTPUT_BYTES};

// The runtime card window already reserves 8 KiB for a checked diff, including
// its annotations. Byte offsets in the rendered page therefore fit in u16.
const TEXT_BYTES: usize = 6144;
const MAX_MARKS: usize = 448;
const OVERVIEW_LINES: usize = 16;
const PAGE_LINES: usize = 48;
const _: () = assert!(
    TEXT_BYTES + MAX_MARKS * size_of::<Range<u16>>() + size_of::<CheckpointDiff>()
        <= MAX_DIFF_OUTPUT_BYTES
);

/// Position in the checked projection, never a path or a retained snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiffCursor {
    line: usize,
    byte: usize,
    pub(super) binding: [u8; 32],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiffPage {
    /// Sorted UTF-8 spans in the unified text, excluding signs and context.
    pub changed: Box<[Range<u16>]>,
    pub hidden_hunks: usize,
    pub hidden_lines: usize,
    pub partial_lines: usize,
    pub next: Option<DiffCursor>,
}

struct Hunk {
    heading: String,
    lines: Range<usize>,
}

struct Row<'a> {
    hunk: usize,
    sign: char,
    text: &'a str,
    partner: Option<&'a str>,
}

pub(super) fn page(before: &str, after: &str, cursor: Option<DiffCursor>) -> CheckpointDiff {
    let old = before.split_inclusive('\n').collect::<Vec<_>>();
    let new = after.split_inclusive('\n').collect::<Vec<_>>();
    // A pathological repeated-line comparison must not monopolize the
    // background reader. Discard approximate, deadline-limited groupings so
    // that a cursor never silently switches to another interpretation.
    let deadline = Instant::now() + Duration::from_secs(2);
    let operations = capture_diff_slices_deadline(Algorithm::Histogram, &old, &new, Some(deadline));
    if Instant::now() >= deadline {
        return CheckpointDiff::Unavailable {
            reason: "checked snapshot exceeded the diff work limit",
        };
    }
    let mut hunks = Vec::new();
    let mut rows = Vec::new();
    for group in group_diff_ops(operations, 2) {
        let (Some(first), Some(end)) = (group.first(), group.last()) else {
            continue;
        };
        let (i, j) = (first.old_range().start, first.new_range().start);
        let (Some(old_len), Some(new_len)) = (
            end.old_range().end.checked_sub(i),
            end.new_range().end.checked_sub(j),
        ) else {
            return CheckpointDiff::Unavailable {
                reason: "invalid diff hunk range",
            };
        };
        let heading = format!(
            "@@ -{},{} +{},{} @@\n",
            i + usize::from(old_len != 0),
            old_len,
            j + usize::from(new_len != 0),
            new_len
        );
        let start = rows.len();
        let hunk = hunks.len();
        for op in group {
            let (kind, before, after) = op.as_tag_tuple();
            let (Some(removed), Some(added)) = (old.get(before), new.get(after)) else {
                return CheckpointDiff::Unavailable {
                    reason: "invalid diff operation range",
                };
            };
            if kind == DiffTag::Equal {
                rows.extend(removed.iter().map(|text| Row {
                    hunk,
                    sign: ' ',
                    text,
                    partner: None,
                }));
                continue;
            }
            for (sign, source, other) in [('-', removed, added), ('+', added, removed)] {
                rows.extend(source.iter().enumerate().map(|(index, text)| Row {
                    hunk,
                    sign,
                    text,
                    partner: other.get(index).copied(),
                }));
            }
        }
        hunks.push(Hunk {
            heading,
            lines: start..rows.len(),
        });
    }
    render(&hunks, &rows, cursor)
}

// Reserve room for both sides first, then distribute spare hunk slots
// across the full interval.
fn sample(range: Range<usize>, limit: usize, sides: [Option<usize>; 2]) -> BTreeSet<usize> {
    if range.len() <= limit {
        return range.collect();
    }
    let mut chosen = sides.into_iter().flatten().collect::<BTreeSet<_>>();
    for n in [0, limit - 1].into_iter().chain(1..limit - 1) {
        if chosen.len() == limit {
            break;
        }
        chosen.insert(range.start + n * (range.len() - 1) / (limit - 1));
    }
    chosen
}

fn overview(hunks: &[Hunk], rows: &[Row<'_>]) -> Vec<usize> {
    let sides = ['-', '+'].map(|sign| rows.iter().find(|row| row.sign == sign).map(|row| row.hunk));
    let selection = sample(0..hunks.len(), OVERVIEW_LINES / 2, sides);
    let allowance = OVERVIEW_LINES / selection.len();
    let mut indices = Vec::new();
    for index in selection {
        let lines = &hunks[index].lines;
        let sides = ['-', '+'].map(|sign| lines.clone().find(|&line| rows[line].sign == sign));
        // Within one hunk favor contiguous runs at both ends. Scattering
        // every line would spend half the visible frame on gap markers.
        let mut chosen = sides.into_iter().flatten().collect::<BTreeSet<_>>();
        for line in lines
            .clone()
            .zip(lines.clone().rev())
            .flat_map(|(start, end)| [start, end])
        {
            if chosen.len() >= allowance {
                break;
            }
            chosen.insert(line);
        }
        indices.extend(chosen);
    }
    indices
}

fn render(hunks: &[Hunk], rows: &[Row<'_>], cursor: Option<DiffCursor>) -> CheckpointDiff {
    let start = cursor.unwrap_or_default();
    if rows
        .get(start.line)
        .is_none_or(|row| !row.text.trim_end_matches('\n').is_char_boundary(start.byte))
    {
        return CheckpointDiff::Unavailable {
            reason: "checked diff page unavailable",
        };
    }
    let preview = cursor.is_none()
        && (rows.len() > OVERVIEW_LINES
            || rows.iter().map(|row| row.text.len()).sum::<usize>() > 4096);
    let selected = if preview {
        overview(hunks, rows)
    } else {
        (start.line..rows.len())
            .take(PAGE_LINES)
            .collect::<Vec<_>>()
    };
    let mut text = String::with_capacity(TEXT_BYTES);
    text.push_str("--- before\n+++ after\n");
    let mut marks = Vec::new();
    let mut info = DiffPage {
        hidden_lines: rows.len(),
        hidden_hunks: hunks.len(),
        next: preview.then_some(DiffCursor::default()),
        ..Default::default()
    };
    let mut hunk = None;
    let mut previous = None;
    let inline_deadline = Instant::now() + Duration::from_millis(75);
    for &index in &selected {
        let row = &rows[index];
        let source = row.text.strip_suffix('\n').unwrap_or(row.text);
        let offset = if index == start.line { start.byte } else { 0 };
        let entering = hunk != Some(row.hunk);
        // Reserve a heading, continuation marks, newline annotation and the
        // final omission counts before assigning bytes to this line.
        let available = TEXT_BYTES.saturating_sub(text.len() + 192);
        let remaining = &source[offset..];
        if !preview && previous.is_some() && (available == 0 || remaining.len() > available) {
            break;
        }
        if entering {
            hunk = Some(row.hunk);
            text.push_str(&hunks[row.hunk].heading);
            info.hidden_hunks -= 1;
        } else if previous != Some(index - 1) {
            text.push_str("…\n");
        }
        let allowance = if preview {
            4096 / selected.len()
        } else {
            available
        };
        let length = cut_at(remaining, allowance);
        let cut = length < remaining.len();
        text.push(row.sign);
        if offset > 0 {
            text.push('…');
        }
        let begin = text.len();
        text.push_str(&remaining[..length]);
        if offset > 0 || cut {
            info.partial_lines += 1;
        } else if let Some(partner) = row.partner {
            mark_words(
                source,
                partner.trim_end_matches('\n'),
                begin,
                &mut marks,
                inline_deadline,
            );
        }
        if cut {
            text.push('…');
        }
        text.push('\n');
        if !cut && !row.text.ends_with('\n') {
            text.push_str(DIFF_NO_NEWLINE);
        }
        info.hidden_lines -= 1;
        previous = Some(index);
        if !preview {
            info.next = if cut {
                Some(DiffCursor {
                    line: index,
                    byte: offset + length,
                    ..start
                })
            } else if index + 1 < rows.len() {
                Some(DiffCursor {
                    line: index + 1,
                    byte: 0,
                    ..start
                })
            } else {
                None
            };
            if cut {
                break;
            }
        }
    }
    let truncated = info.hidden_lines != 0 || info.partial_lines != 0;
    if truncated {
        let _ = writeln!(
            text,
            "[{} hunks, {} lines hidden · {} clipped]",
            info.hidden_hunks, info.hidden_lines, info.partial_lines
        );
    }
    debug_assert!(text.len() <= TEXT_BYTES);
    text.shrink_to_fit();
    info.changed = marks.into_boxed_slice();
    CheckpointDiff::Available {
        text,
        truncated,
        page: info,
    }
}

// Keep the redaction token intact even at a page seam.
fn cut_at(text: &str, limit: usize) -> usize {
    let end = text.floor_char_boundary(limit.min(text.len()));
    if let Some(start) = text[..end].rfind('[')
        && end - start < crate::redaction::MARKER.len()
        && text[start..].starts_with(crate::redaction::MARKER)
    {
        return start;
    }
    end
}

fn mark_words(
    line: &str,
    partner: &str,
    offset: usize,
    marks: &mut Vec<Range<u16>>,
    deadline: Instant,
) {
    if line.len().max(partner.len()) > 4096
        || marks.len() >= MAX_MARKS
        || Instant::now() >= deadline
    {
        return;
    }
    let words = line.split_word_bounds().collect::<Vec<_>>();
    let other = partner.split_word_bounds().collect::<Vec<_>>();
    let changes = capture_diff_slices_deadline(Algorithm::Myers, &words, &other, Some(deadline));
    if Instant::now() >= deadline {
        return;
    }
    let mut cursor = offset;
    for op in changes {
        let bytes = words[op.old_range()]
            .iter()
            .map(|word| word.len())
            .sum::<usize>();
        if op.tag() != DiffTag::Equal && bytes > 0 {
            marks.push(cursor as u16..(cursor + bytes) as u16);
            if marks.len() == MAX_MARKS {
                break;
            }
        }
        cursor += bytes;
    }
}

#[cfg(test)]
mod tests;
