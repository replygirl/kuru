mod syntax;

use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};

use super::super::{
    tests::{fixture, progress},
    transcript,
};
use super::*;

fn conversation(speaker: &str, body: &str) -> View {
    let mut view = fixture();
    view.show_scene = false;
    view.transcript.push((speaker.to_owned(), body.to_owned()));
    // These fixtures inspect formatting and links across the entire body.
    // Prompt previews and their controls are covered by the thread tests.
    if speaker == "user" {
        view.transcript_navigation
            .expanded_prompts
            .insert(view.transcript.items[0].id.clone());
    }
    view
}

pub(super) fn frame(view: &View, width: u16, height: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| draw(frame, view))
        .unwrap()
        .buffer
        .clone()
}

pub(super) fn screen(buffer: &Buffer) -> String {
    buffer
        .content
        .chunks(usize::from(buffer.area.width))
        .map(|row| {
            let mut rendered = String::new();
            let mut x = 0;
            while let Some(cell) = row.get(x) {
                rendered.push_str(cell.symbol());
                x += match cell.diff_option {
                    ratatui::buffer::CellDiffOption::ForcedWidth(width) => usize::from(width.get()),
                    _ => cell.symbol().width().max(1),
                };
            }
            rendered
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn assert_style(buffer: &Buffer, word: &str, modifier: Modifier) {
    let letters = word.graphemes(true).collect::<Vec<_>>();
    assert!(
        buffer.content.windows(letters.len()).any(|cells| {
            cells
                .iter()
                .zip(&letters)
                .all(|(cell, text)| cell.symbol() == *text && cell.modifier.contains(modifier))
        }),
        "{word} missing {modifier:?}\n{}",
        screen(buffer)
    );
}

#[test]
fn markdown_messages_and_replies_keep_emphasis_nested_markers_and_code_in_real_frames() {
    let body = "# __Heading__ and _slant_\n> **Quoted** ~~stale~~\n7. Start\n   - [x] *ready*\n      12) __nested__\n   + [ ] open\n---\n    `literal` **code**\n```rust\n- **raw**\n```\nUse `cargo check` for **validation**, keep `unfinished";
    for width in [40, 80, 120] {
        for depth in [theme::Depth::None, theme::Depth::Ansi16, theme::Depth::Rgb] {
            let mut view = conversation("user", body);
            view.transcript
                .push_speaker(("Part".into(), body.into()), "part-id");
            view.theme = Theme::new(&kuru_core::UiConfig::default(), depth);
            let buffer = frame(&view, width, 55);
            let text = screen(&buffer);
            for needle in [
                "Heading and slant",
                "▎ Quoted stale",
                "7. Start",
                "   • ☑ ready",
                "      12) nested",
                "   • ☐ open",
                "│ `literal` **code**",
                "┌─ rust",
                "│ - **raw**",
                "└─",
                "cargo check",
                "`unfinished",
            ] {
                assert_eq!(text.matches(needle).count(), 2, "{width}: {needle}\n{text}");
            }
            assert_eq!(
                // The two rules stay independent in a paired exchange.
                text.lines()
                    .skip(2)
                    .flat_map(|row| row.split('│'))
                    .filter(|line| line.trim_start().starts_with("──────────"))
                    .count(),
                2
            );
            for word in ["Heading", "Quoted", "nested", "validation"] {
                assert_style(&buffer, word, Modifier::BOLD);
            }
            assert_style(&buffer, "slant", Modifier::ITALIC);
            assert_style(&buffer, "ready", Modifier::ITALIC);
            assert_style(&buffer, "stale", Modifier::CROSSED_OUT);
            if depth == theme::Depth::None {
                assert_style(&buffer, "cargo check", Modifier::REVERSED);
            }
            if depth == theme::Depth::Rgb {
                let code = buffer
                    .content
                    .windows(11)
                    .find(|cells| {
                        cells.iter().map(|cell| cell.symbol()).collect::<String>() == "cargo check"
                    })
                    .unwrap();
                assert_eq!(Some(code[0].fg), view.theme.color(AMBER));
                assert_eq!(Some(code[0].bg), view.theme.color(RAISED));
            }
        }
    }
}

#[test]
fn markdown_keeps_literal_prose_and_application_messages_unchanged() {
    let literal = r#"as_is foo__bar__baz a*b*c 2 * 3 * 4
src/**/*.rs *.toml *.rs
\*escaped\* \_literal\_ \[link](https://example.org)
![**logo**](x.png) [^aside] $a*b*c$
<kbd>**raw**</kbd> &amp; **unfinished _ `"#;
    let view = conversation("user", literal);
    let text = screen(&frame(&view, 100, 35));
    for line in literal.lines() {
        assert!(text.contains(line), "{line}\n{text}");
    }
    let mut view = fixture();
    let data = "- [x] **literal**\n# _still literal_\n```";
    for who in [
        "config", "help", "status", "error", "kuru", "system", "notice", "mcp", "jobs", "tool",
    ] {
        view.transcript.push((who.into(), data.into()));
    }
    let text = screen(&frame(&view, 80, 72));
    for line in data.lines() {
        assert_eq!(text.matches(line).count(), 10, "{line}\n{text}");
    }
}

#[test]
fn markdown_wrap_uses_terminal_graphemes_preserves_spaces_and_keeps_hanging_items() {
    let view = conversation(
        "user",
        "7. Build 猫 tools safely\n\na\u{301}bcdef\n   - follow 👨‍👩‍👧‍👦 up",
    );
    let rows = item_layout(
        &view,
        0,
        12,
        Capture::Window {
            start: 0,
            take: 100,
        },
        None,
    )
    .0
    .rows;
    let lines = rows
        .iter()
        .map(|row| row.line.to_string())
        .collect::<Vec<_>>();
    assert!(rows.iter().all(|row| row.line.width() <= 12));
    assert_eq!(&lines[1..5], ["7. Build 猫 ", "   tools ", "   safely", ""]);
    assert_eq!(lines[5], "a\u{301}bcdef");
    assert_eq!(lines[6], "   • follow ");
    assert_eq!(lines[7], "     👨‍👩‍👧‍👦 up");
    assert_eq!(clipped("猫猫", 3), "猫…");
    assert_eq!(clipped("word", 0), "");
}

#[test]
fn single_run_wrap_matches_styled_graphemes_and_source_rows() {
    let view = fixture();
    for text in [
        "",
        " a  b  longword  end ",
        "a b c def   ghi",
        "a\tb\u{7}cd",
        "word e\u{301} 猫 👩‍💻",
    ] {
        for width in 1..=text.len() + 1 {
            let render = |multiple, capture| {
                let mut spans = vec![Span::styled(text, bold(&view.theme, LILAC))];
                if multiple {
                    // Force the general wrapper without changing any cells.
                    spans.push(Span::raw(""));
                }
                let mut flow = Flow::new(&view, width, capture);
                flow.literal(Line::from(spans));
                let lines = flow
                    .rows
                    .into_iter()
                    .map(|row| row.line)
                    .collect::<Vec<_>>();
                (lines, flow.found)
            };
            let window = || Capture::Window { start: 0, take: 64 };
            assert_eq!(
                render(false, window()),
                render(true, window()),
                "{width} {text:?}"
            );
            for byte in text.as_bytes() {
                let find = || Capture::Find(std::ptr::from_ref(byte) as usize);
                assert_eq!(
                    render(false, find()),
                    render(true, find()),
                    "{width} {text:?}"
                );
            }
        }
    }
}

#[test]
fn markdown_link_destinations_are_bounded_sanitized_and_only_trusted_runs_are_clickable() {
    let body = "[Guide](https://example.org/doc) [https://ok.org](https://ok.org)\n[https://liar.org](https://other.org)\n[untrusted](javascript:alert)\n[hidden](https://foo:secret@other.org)\n[encoded](https://example.org/%1Bmessage)\n[bad](https://ex.org/\x1b]52;injected\x07)\n[label](https://incomplete";
    let mut view = conversation("user", body);
    let fallback = screen(&frame(&view, 100, 35));
    assert!(fallback.contains("Guide (https://example.org/doc)"));
    assert_eq!(fallback.matches("https://ok.org").count(), 1);
    assert!(!fallback.contains(['\x07', '\x1b']));
    view.hyperlinks = true;
    let linked = screen(&frame(&view, 100, 35));
    assert!(linked.contains("\x1b]8;;https://example.org/doc\x1b\\Guide\x1b]8;;\x1b\\"));
    assert_eq!(linked.matches("\x1b]8;;").count(), 4, "{linked}");
    for inert in [
        "https://liar.org (https://other.org)",
        "javascript:alert",
        "https://foo:secret@other.org",
        "52;injected",
        "https://example.org/%1Bmessage",
        "[label](https://incomplete",
    ] {
        assert!(linked.contains(inert), "{linked}");
    }
    assert!(!linked.contains("\x1b]52"));
    assert!(!linked.contains('\x07'));
}

#[test]
fn markdown_column_cells_wrap_and_stack_with_their_headers() {
    let body = "| **Region** | _Status_ | Next | Detail |\n|:---|---:|---|---|\n| 北 | ~~old~~ | [read](https://e.org) | longer than one column |\n| New | On | ``a|b`` | keep \\| pipe |";
    let view = conversation("user", body);
    for width in [40, 80, 120] {
        let buffer = frame(&view, width, 40);
        let text = screen(&buffer);
        assert_style(&buffer, "Region", Modifier::BOLD);
        assert_style(&buffer, "Status", Modifier::ITALIC);
        assert_style(&buffer, "old", Modifier::CROSSED_OUT);
        for token in [
            "北",
            "longer",
            "column",
            "a|b",
            "keep \\| pipe",
            "https://e.org",
        ] {
            assert!(text.contains(token), "{width}: {token}\n{text}");
        }
        if width == 40 {
            assert!(
                text.contains("• Region: 北")
                    && text.contains("Status: old")
                    && text.contains("• Region: New"),
                "{text}"
            );
        } else {
            assert!(text.contains("─┼─") && text.contains(" │ "), "{text}");
        }
    }
}

#[test]
fn markdown_resume_search_and_resize_agree_with_full_rows_in_long_tables_and_lists() {
    let mut body = String::from("| Item | Note | Link | More |\n| --- | --- | --- | --- |\n");
    for row in 0..48 {
        body.push_str(&format!("| repeated very long value left{row:02} | right{row:02} | [link{row:02}](https://e.org/{row:02}) | tail |\n"));
    }
    body.push_str("1. Parent\n  - Children\n");
    for row in 0..48 {
        body.push_str(&format!(
            "    {row}. more words that wrap here and marker{row:02}\n"
        ));
    }
    let mut view = conversation("assistant", &body);
    view.hyperlinks = true;
    let id = view.transcript.item_id(0).unwrap().clone();
    for width in [80, 40, 120, 80] {
        let content = width - 2 * padding(width);
        let full = item_layout(
            &view,
            0,
            content,
            Capture::Window {
                start: 0,
                take: usize::MAX,
            },
            None,
        )
        .0
        .rows;
        let height = item_layout(&view, 0, content, Capture::Count, None).0.row;
        assert_eq!(height, full.len());
        let mut resume = None;
        for start in (0..height).step_by(7) {
            let (flow, point) = item_layout(
                &view,
                0,
                content,
                Capture::Window { start, take: 7 },
                resume,
            );
            assert!(
                flow.rows.iter().map(|row| &row.line).eq(full
                    .iter()
                    .skip(start)
                    .take(7)
                    .map(|row| &row.line)),
                "mismatched rows at {start} on {width}"
            );
            resume = point;
        }
        for (query, visible) in [
            ("left23", "left23"),
            ("right23", "right23"),
            ("https://e.org/23", "link23"),
            ("marker21", "marker21"),
        ] {
            let byte = body.find(query).unwrap();
            let row = source_row(&view, &id, byte, content);
            assert!(
                full[row].line.to_string().contains(visible),
                "{query} at {width}: {}",
                full[row].line
            );
            view.transcript_navigation.match_byte = Some((id.clone(), byte));
            clamp_scroll(&mut view, Rect::new(0, 0, width, 28));
            let first = frame(&view, width, 28);
            assert!(screen(&first).contains(visible));
            assert_eq!(first, frame(&view, width, 28));
            assert!(
                matches!(&view.transcript_navigation.position, transcript::Position::Reading(anchor) if anchor.row == transcript::ReadRow::Text(row))
            );
        }
    }
}

#[test]
fn markdown_draft_preserves_markers_until_complete_and_recovers_from_truncated_blocks() {
    let mut view = fixture();
    let mut snapshot = progress("answer", 1, 1);
    for (tail, truncated, expected) in [
        ("- [", false, "• ["),
        ("- [x] _done_", false, "• ☑ done"),
        ("```ru", false, "```ru"),
        ("```rust\n**raw**", false, "│ **raw**"),
        ("```rust\n**raw**\n``", false, "│ ``"),
        ("| A | B |\n| --- | --", false, "| --- | --"),
        ("| A | B |\n| --- | --- |\n| partial", false, "| partial"),
        (
            "| A | B |\n| --- | --- |\n| **left** | _right_ |",
            false,
            "right",
        ),
        ("**tail**\n```\n# Heading", true, "Heading"),
        ("**tail**\n```", true, "**tail**"),
        (
            "inside fence\n\n**still literal**",
            true,
            "**still literal**",
        ),
        ("**tail**\n\n```\n# Heading", true, "Heading"),
        (
            "| _row_ | value |\n| ***last*** | value |",
            true,
            "| _row_ | value |",
        ),
    ] {
        snapshot.text_tail = tail.into();
        snapshot.text_truncated = truncated;
        view.preview = Some(snapshot.clone());
        let text = screen(&frame(&view, 80, 35));
        assert!(text.contains(expected), "{tail}\n{text}");
        if tail.starts_with("| A") && tail.contains("--- |\n|") {
            assert!(text.contains("─┼─"), "{text}");
        }
    }
}

#[test]
fn markdown_link_paints_are_self_contained_and_disappearing_labels_are_rewritten() {
    let destination = "https://example.org/_path_";
    let mut view = conversation(
        "assistant",
        &format!("[{destination}]({destination})\n[Details](https://example.org)"),
    );
    view.hyperlinks = true;
    let clickable = frame(&view, 80, 30);
    assert!(screen(&clickable).contains(&format!(
        "\x1b]8;;{destination}\x1b\\{destination}\x1b]8;;\x1b\\"
    )));
    let mut updated = conversation("assistant", "https://example.org/_path_\nDetails");
    updated.hyperlinks = true;
    let plain = frame(&updated, 80, 30);
    let changes = clickable.diff(&plain);
    let output = changes
        .iter()
        .map(|(_, _, cell)| cell.symbol())
        .collect::<String>();
    assert!(
        output.contains(destination) && output.contains("Details"),
        "{output}"
    );
    assert!(!output.contains('\x1b'));
}

#[test]
fn markdown_malformed_delimiters_and_unicode_stay_visible() {
    let literals = [
        "**open猫",
        "``raw👨‍👩‍👧‍👦",
        "[x](unclosed",
        "![**img**](url)",
        "2*3*4",
        "foo_bar_baz",
        "a**b**c",
        "``a`b",
        "\\*a\\*",
        "~~猫",
        "~嗨~",
        "_word",
        "$*literal*$",
        "[^footnote]",
    ];
    let body = literals.join("\n");
    let view = conversation("user", &body);
    let buffer = frame(&view, 80, 40);
    let text = screen(&buffer);
    for line in literals {
        assert!(text.contains(line), "{line}\n{text}");
    }
}

#[test]
fn markdown_stacked_tables_repeat_only_bounded_labels_after_a_full_numbered_legend() {
    let body = format!(
        "| {} | Two | Three | Four |\n| --- | --- | --- | --- |\n{}",
        "Q".repeat(2048),
        "| a | b | c | d |\n".repeat(200)
    );
    let view = conversation("user", &body);
    let count = item_layout(&view, 0, 36, Capture::Count, None).0.row;
    assert!(
        count < 128 + 200 * 4,
        "a long label was repeated per data row"
    );
    let rows = item_layout(
        &view,
        0,
        36,
        Capture::Window {
            start: 0,
            take: count,
        },
        None,
    )
    .0
    .rows;
    let text = rows
        .iter()
        .map(|row| row.line.to_string())
        .collect::<String>();
    assert_eq!(text.matches('Q').count(), 2048);
    assert_eq!(text.matches("Column 2: Two").count(), 1);
    assert_eq!(text.matches("Column 1: a").count(), 200);
    assert_eq!(text.matches("Column 4: d").count(), 200);
}

#[test]
fn markdown_search_finds_a_duplicate_destination_even_when_clicks_are_disabled() {
    let body = "First\nA long line leading up to [https://e.org](https://e.org)\r\nMore";
    let view = conversation("assistant", body);
    let id = view.transcript.item_id(0).unwrap();
    let row = source_row(&view, id, body.rfind("https://e.org").unwrap(), 18);
    let rendered = item_layout(
        &view,
        0,
        18,
        Capture::Window {
            start: row,
            take: 1,
        },
        None,
    )
    .0
    .rows;
    assert!(row > 2 && rendered[0].line.to_string().contains("https://e.org"));
    assert_eq!(source_row(&view, id, body.rfind('\n').unwrap(), 18), 2);
    assert_eq!(source_row(&view, id, body.len(), 18), 0);
}

#[test]
fn markdown_indented_code_keeps_list_syntax_and_continuations_keep_their_indent() {
    let view = conversation(
        "assistant",
        "    - **source**\n    12. _literal_\n\t- [x] code\n3. Plan\n    - first\n      a continuation across several short lines",
    );
    let buffer = frame(&view, 28, 30);
    let text = screen(&buffer);
    for part in [
        "│ - **source**",
        "│ 12. _literal_",
        "│ - [x] code",
        "3. Plan",
        "    • first",
    ] {
        assert!(text.contains(part), "{part}\n{text}");
    }
    for continuation in ["a continuation", "across several", "short lines"] {
        assert!(
            text.lines()
                .any(|line| line.trim_end() == format!("       {continuation}")),
            "{text}"
        );
    }
}

#[test]
fn markdown_visible_draft_tail_matches_uninterrupted_layout_after_hidden_openings() {
    let view = fixture();
    let table =
        "| A | B | C | D |\n|---|---|---|---|\n".to_string() + &"| *A* | B | C | D |\n".repeat(20);
    let list = "1. __Plan__\n".to_string() + &"    - [ ] continue here\n".repeat(20);
    for body in [
        &table[..],
        &list,
        "```rust\n- raw\n\n**raw**\n_unchanged_\n```\n> text",
        "    *code*\n    literal\n\t**verbatim**\nnormal\ntext\n",
        "end of block\n\n**uncertain**\n```\n---\n# Heading\n",
        "line 1\nline 2\nA | B\n--- | ---\nleft | right\n",
    ] {
        for width in [32, 80] {
            for truncated in [false, true] {
                let format = Format::Draft { truncated };
                let mut all = Flow::new(
                    &view,
                    width,
                    Capture::Window {
                        start: 0,
                        take: usize::MAX,
                    },
                );
                all.body(body, format, None);
                for height in 1..=4 {
                    let mut tail = Flow::new(&view, width, Capture::Tail(height));
                    tail.body(body, format, None);
                    assert_eq!(tail.row > height, all.row > height);
                    assert!(
                        tail.rows.iter().rev().map(|row| &row.line).eq(all
                            .rows
                            .iter()
                            .rev()
                            .take(height)
                            .map(|row| &row.line)),
                        "{width}x{height} truncated={truncated}\n{body}"
                    );
                }
            }
        }
    }
}
