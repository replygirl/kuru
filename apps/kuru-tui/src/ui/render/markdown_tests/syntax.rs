use super::*;
use crate::ui::syntax::Token;

fn assert_foreground(buffer: &Buffer, word: &str, expected: ratatui::style::Color) {
    assert!(word.is_ascii());
    assert!(
        buffer.content.windows(word.len()).any(|cells| {
            cells
                .iter()
                .zip(word.bytes())
                .all(|(cell, byte)| cell.symbol().as_bytes() == [byte] && cell.fg == expected)
        }),
        "missing {word:?} in {expected:?}\n{}",
        screen(buffer)
    );
}

#[test]
fn syntax_labels_select_real_tokens_inside_the_fence() {
    for (labels, source, word, kind) in [
        ("rust rs Rust", "let value = 42;", "let", Token::Keyword),
        ("python py", "def greet(name):", "def", Token::Keyword),
        ("javascript js", "const foo = 12;", "const", Token::Keyword),
        (
            "typescript ts",
            "type Option = Value;",
            "type",
            Token::Keyword,
        ),
        ("jsx tsx", "return <View />;", "return", Token::Keyword),
        ("go", "func hello() {}", "func", Token::Keyword),
        ("java", "public class App {}", "public", Token::Keyword),
        ("kotlin kt", "fun main() {}", "fun", Token::Keyword),
        ("swift", "var item = 7", "var", Token::Keyword),
        ("c", "#include <stdio.h>", "include", Token::Keyword),
        ("cpp C++", "template<class T>", "template", Token::Keyword),
        ("C# csharp cs", "using System;", "using", Token::Keyword),
        ("ruby rb", "def greet(name)", "def", Token::Keyword),
        ("php", "echo $item;", "echo", Token::Keyword),
        ("sql", "SELECT * FROM table", "SELECT", Token::Keyword),
        ("shell bash sh", "echo hello", "echo", Token::Keyword),
        (
            "PowerShell pwsh ps1",
            "Write-Output $name",
            "Write-Output",
            Token::Function,
        ),
        ("json", "{\"key\":true}", "true", Token::Keyword),
        ("yaml yml", "server: foo", "server", Token::Keyword),
        ("toml", "port = 80", "port", Token::Keyword),
        (
            "html xml",
            "<article>text</article>",
            "<article",
            Token::Keyword,
        ),
        ("css", "p { color: red }", "color", Token::Keyword),
        ("markdown md", "## title", "##", Token::Keyword),
        ("Dockerfile", "FROM scratch", "FROM", Token::Keyword),
        ("Makefile", "build: all", "build", Token::Keyword),
        ("diff patch", "+added\n-removed", "added", Token::String),
    ] {
        for label in labels.split_whitespace() {
            let body = format!("```{label}\n{source}\n```");
            let view = conversation("assistant", &body);
            let color = view.theme.code(kind).fg.unwrap();
            assert_ne!(Some(color), view.theme.color(TEXT));
            assert_foreground(&frame(&view, 80, 24), word, color);
        }
    }
}

#[test]
fn syntax_uses_independent_roles_inside_the_same_line_and_keeps_controls_inert() {
    let body = "~~~rs\r\nlet value: Thing = call(42, \"text\"); // line\r\nlet \x1b]8;;file://no\x07shown = 2;\r\n~~~\r\n`let inline`";
    let mut view = conversation("user", body);
    let mut config = kuru_core::UiConfig::default();
    config.palette.insert("variable".into(), "#FE5531".into());
    view.theme = Theme::new(&config, theme::Depth::Rgb);
    let buffer = frame(&view, 120, 24);
    for (word, kind) in [
        ("let", Token::Keyword),
        ("value", Token::Variable),
        ("Thing", Token::Type),
        ("=", Token::Operator),
        ("call", Token::Function),
        ("42", Token::Number),
        ("\"text\"", Token::String),
        (";", Token::Punctuation),
        ("// line", Token::Comment),
    ] {
        assert_foreground(&buffer, word, view.theme.code(kind).fg.unwrap());
    }
    assert_foreground(&buffer, "let inline", view.theme.color(AMBER).unwrap());
    let text = screen(&buffer);
    assert!(
        text.contains("shown = 2;") && !text.contains(['\x07', '\x1b']),
        "{text}"
    );
}

#[test]
fn syntax_falls_back_without_losing_unbounded_or_unclosed_text() {
    let oversized = format!(
        "```rs\nlet sample = 1;\n{}\n```",
        "let item = x;\n".repeat(5000)
    );
    let overlong = format!("```rs\nlet sample = 1;\n{}\n```", "あ".repeat(1400));
    for body in [
        "```\nlet sample = 1;\n```",
        "```missing\nlet sample = 1;\n```",
        "```rust\nlet sample = 1;",
        "~~~~rust\nlet sample = 1;\n~~~",
        &oversized,
        &overlong,
    ] {
        let view = conversation("assistant", body);
        let mut flow = Flow::new(
            &view,
            80,
            Capture::Window {
                start: 0,
                take: usize::MAX,
            },
        );
        flow.body(body, Format::Message, None);
        let mut source = String::new();
        for span in flow.rows.iter().flat_map(|row| &row.line.spans) {
            if span.style.bg == view.theme.color(RAISED) {
                assert_eq!(span.style.fg, view.theme.color(AMBER));
                source.push_str(&span.content);
            }
        }
        let lines = body
            .lines()
            .skip(1)
            .filter(|line| *line != "```")
            .collect::<String>();
        assert_eq!(source, lines);
    }
}

#[test]
fn syntax_draft_highlights_an_open_block_and_stays_flat_after_truncation() {
    let mut view = fixture();
    let mut preview = progress("turn", 1, 1);
    preview.text_tail =
        "```py\nx = '''start\n".to_owned() + &"inside\n".repeat(40) + "continued # text";
    view.preview = Some(preview.clone());
    assert_foreground(
        &frame(&view, 80, 36),
        "continued # text",
        view.theme.code(Token::String).fg.unwrap(),
    );
    preview.seq += 1;
    preview.text_tail = "```rust\nlet draft = 1;".into();
    view.preview = Some(preview.clone());
    assert_foreground(
        &frame(&view, 80, 36),
        "let",
        view.theme.code(Token::Keyword).fg.unwrap(),
    );
    preview.seq += 1;
    preview.text_truncated = true;
    preview.text_tail = "some code\n\nlet draft = 1;".into();
    view.preview = Some(preview.clone());
    assert_foreground(
        &frame(&view, 80, 36),
        "let draft = 1;",
        view.theme.color(TEXT).unwrap(),
    );
}

#[test]
fn syntax_navigation_retains_multiline_state_and_plain_layout() {
    let mut body = String::from("```rs\n/* first\n");
    for row in 0..50 {
        body.push_str(&format!(
            "note{row:02} 界\te\u{301} **literal** wraps without disturbing a combined family 👨‍👩‍👧‍👦\n"
        ));
    }
    body.push_str("*/\nlet name = r##\"\n");
    for row in 0..50 {
        body.push_str(&format!(
            "value{row:02} \tsecond 界, \"# still a string, not // a comment\n"
        ));
    }
    body.push_str(&"long_👨‍👨‍👧‍👦".repeat(60));
    body.push_str("\n\"##;\nlet finish = 12;\n```");
    let mut colored = conversation("assistant", &body);
    let mut plain = colored.clone();
    plain.theme = Theme::new(&kuru_core::UiConfig::default(), theme::Depth::None);
    let id = colored.transcript.item_id(0).unwrap().clone();
    for width in [80, 40, 120, 80] {
        let cols = if width == 120 { 82 } else { width - 4 };
        let full = |view| {
            item_layout(
                view,
                0,
                cols,
                Capture::Window {
                    start: 0,
                    take: usize::MAX,
                },
                None,
            )
            .0
            .rows
        };
        let all = full(&colored);
        let text = full(&plain);
        assert_eq!(
            all.len(),
            item_layout(&colored, 0, cols, Capture::Count, None).0.row
        );
        assert_eq!(
            all.len(),
            item_layout(&plain, 0, cols, Capture::Count, None).0.row
        );
        assert!(
            all.iter()
                .map(|r| r.line.to_string())
                .eq(text.iter().map(|r| r.line.to_string()))
        );
        let mut resume = None;
        for start in (0..all.len()).step_by(7) {
            let (flow, point) = item_layout(
                &colored,
                0,
                cols,
                Capture::Window { start, take: 7 },
                resume,
            );
            assert!(
                flow.rows.iter().map(|r| &r.line).eq(all
                    .iter()
                    .skip(start)
                    .take(7)
                    .map(|r| &r.line)),
                "row {start} at {cols}"
            );
            resume = point;
        }
        for (query, kind) in [
            ("note33", Token::Comment),
            ("value26", Token::String),
            ("finish", Token::Variable),
        ] {
            let byte = body.find(query).unwrap();
            let row = source_row(&colored, &id, byte, cols);
            assert_eq!(source_row(&plain, &id, byte, cols), row);
            for view in [&mut colored, &mut plain] {
                view.transcript_navigation.match_byte = Some((id.clone(), byte));
                clamp_scroll(view, Rect::new(0, 0, width, 28));
            }
            assert_eq!(
                colored.transcript_navigation.position,
                plain.transcript_navigation.position
            );
            let painted = frame(&colored, width, 28);
            assert_foreground(&painted, query, colored.theme.code(kind).fg.unwrap());
            assert_eq!(painted, frame(&colored, width, 28));
            assert_eq!(screen(&painted), screen(&frame(&plain, width, 28)));
        }
    }
}

#[test]
fn syntax_hidden_draft_restart_follows_the_progress_snapshot_and_viewport() {
    let mut view = fixture();
    view.motion = false;
    let mut preview = progress("turn", 1, 1);
    for (seq, opening, expected) in [(1, "/*", Token::Comment), (2, "//", Token::Keyword)] {
        preview.seq = seq;
        preview.text_tail = format!(
            "```rs\n{opening}\n{}let update = 5;",
            "hidden\n".repeat(200)
        );
        view.preview = Some(preview.clone());
        for (width, height) in [(120, 32), (40, 20), (80, 42)] {
            let shown = frame(&view, width, height);
            assert_foreground(&shown, "let", view.theme.code(expected).fg.unwrap());
            assert!(TRANSCRIPT.with_borrow(|cache| {
                cache
                    .draft
                    .as_ref()
                    .is_some_and(|point| point.seq == seq && point.resume.row > 100)
            }));
            assert_eq!(shown, frame(&view, width, height));
        }
    }
    view.preview = None;
    let _ = frame(&view, 80, 32);
    assert!(TRANSCRIPT.with_borrow(|cache| cache.draft.is_none()));
}
