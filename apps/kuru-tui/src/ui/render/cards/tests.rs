use super::*;
use crate::ui::{
    syntax::Token,
    tests::{card_fixture, fixture},
    transcript::Position,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use kuru_connectors::{CheckpointDiff, DiffCursor, DiffPage};
use kuru_core::{UiConfig, UiThemeName};
use serde_json::json;
use std::sync::Arc;

fn expanded(name: &str, output: &str) -> View {
    let mut view = fixture();
    view.transcript.push(("user".into(), "read results".into()));
    view.transcript.bind_user("plain-session", "card", "main");
    let mut call = (*card_fixture("card", 1)).clone();
    call.name = name.into();
    call.state = ToolCardState::Settled(ToolOutcome::Ok);
    call.output = Some(output.into());
    call.target = Some("notes.rs".into());
    view.refresh_tool_cards((vec![Arc::new(call)], 0));
    view.toggle_tool_card();
    view
}

fn lines(view: &View, width: usize) -> Vec<Line<'static>> {
    let mut flow = Flow::new(
        view,
        width,
        Capture::Window {
            start: 0,
            take: 500,
        },
    );
    draw(view, &view.tool_cards[0], width, false, &mut flow);
    flow.rows.into_iter().map(|row| row.line).collect()
}

fn screen(view: &View) -> String {
    lines(view, 76)
        .iter()
        .map(Line::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn tool_cards_summarize_projection_and_suppress_private_fields() {
    let mut view = expanded("file_write", "OK");
    view.toggle_tool_card();
    let call = Arc::make_mut(&mut view.tool_cards[0].card);
    call.target = Some(format!("visible\n{}", "wide猫".repeat(36)));
    for width in [5, 38, 76, 116] {
        let header = lines(&view, width);
        assert_eq!(header.len(), 1);
        assert!(header[0].width() <= width);
        if width >= 76 {
            let line = header[0].to_string();
            assert!(
                line.contains("visible") && line.contains("Complete · 2 B"),
                "{line}"
            );
            assert!(!line.contains('\n'));
        }
    }
    Arc::make_mut(&mut view.tool_cards[0].card).private_content = true;
    view.toggle_tool_card();
    let text = screen(&view);
    assert!(text.contains("Arguments and result withheld"));
    for marker in ["visible", "2 B", "OK", "notes.txt"] {
        assert!(!text.contains(marker), "{text}");
    }
}

#[test]
fn tool_cards_keep_wrapped_content_inside_the_card() {
    let mut view = expanded("file_edit", "ordinary detail wraps onto another row");
    view.tool_cards[0].diff = Some(Arc::new(CheckpointDiff::Available {
        text: "+long added line that wraps onto another row\n".into(),
        truncated: false,
        page: DiffPage::default(),
    }));
    let rows = lines(&view, 24);
    let text = rows.iter().map(Line::to_string).collect::<Vec<_>>();
    assert!(
        text.iter().skip(1).all(|row| row.starts_with("    ")),
        "{text:?}"
    );
    let changed = text.iter().position(|row| row.contains("+long")).unwrap();
    assert!(text[changed + 1].starts_with("     "));
}

#[test]
fn tool_cards_show_data_by_shape_with_no_unsafe_controls_or_recovery_handles() {
    let cases: &[(&str, serde_json::Value, &[&str])] = &[
        (
            "file_read",
            json!({"offset":3,"line_count":13,"text":"\titem\n猫\tend","omitted_lines":8,"next_offset":6}),
            &[
                "from line 3 of 13",
                "next offset 6",
                "8 lines omitted",
                "        item",
                "猫  end",
            ],
        ),
        (
            "file_list",
            json!({"entries":{"test":"directory","code.rs":"file"},"omitted_bytes":32,"result_id":"private"}),
            &[
                "32 B omitted",
                "2 entries",
                "directory  test",
                "file  code.rs",
            ],
        ),
        (
            "grep",
            json!({"matches":[{"path":"a","line":3,"text":"plain **data**"}],"omitted":{"denied":1,"scan_limit_reached":true,"unreadable":0}}),
            &[
                "1 match",
                "a:3  plain **data**",
                "omitted · denied 1",
                "scan limit reached",
            ],
        ),
        (
            "glob",
            json!({"matches":["a/b/c","d/e"]}),
            &["2 matches", "a/b/c", "d/e"],
        ),
        (
            "web_search",
            json!({"untrusted":true,"sources":[{"title":"**Guide**\u{1b}[2J","url":"https://guide.test/page"}],"answer":"[inert](file:///no)","truncated":true}),
            &[
                "web sources · untrusted",
                "Some search details omitted",
                "**Guide**",
                "https://guide.test/page",
                "[inert](file:///no)",
            ],
        ),
        (
            "web_fetch",
            json!({"untrusted":true,"body_bytes":1024,"truncated":true,"content":"body\n\tsecond"}),
            &[
                "untrusted response",
                "1024 B",
                "truncated true",
                "body",
                "        second",
            ],
        ),
        (
            "shell",
            json!({"success":false,"exit_code":4,"stdout":"","stderr":"\u{1b}[2Jerror\u{7}","kuru_shell":"unrestricted once"}),
            &[
                "Kuru shell · unrestricted once",
                "exit 4",
                "success false",
                "stdout (empty)",
                "stderr",
                "error",
            ],
        ),
        (
            "mcp_widget",
            json!({"isError":true,"content":[{"text":"peer refusal","type":"text"}],"structuredContent":{"n":4,"result_id":"private"}}),
            &["isError true", "peer refusal", "structuredContent", "n 4"],
        ),
        (
            "mcp_widget",
            json!([true,null,{"other":"unknown"}]),
            &["true", "null", "other unknown"],
        ),
    ];
    for (name, output, expected) in cases {
        let text = screen(&expanded(name, &output.to_string()));
        for marker in *expected {
            assert!(text.contains(marker), "missing {marker} in {text}");
        }
        for hidden in [
            "result_id",
            "private",
            "unreadable",
            "\u{1b}",
            "\u{7}",
            "\t",
        ] {
            assert!(!text.contains(hidden), "{text}");
        }
    }
    let text = screen(&expanded(
        "file_read",
        "before [truncated] 32B omitted (result_id=private)tail",
    ));
    assert!(text.contains("32B omittedtail") && !text.contains("private"));
    for malformed in ["{\"result_id\":\"private", "x (result_id=private"] {
        assert!(screen(&expanded("other", malformed)).contains("detail withheld"));
    }
    let text = screen(&expanded("file_read", "{\"key\":123}"));
    assert!(text.contains("{\"key\":123}"));
    assert!(screen(&expanded("mcp", "\tplain text")).contains("        plain text"));
    assert!(screen(&expanded("mcp", "")).contains("(empty result)"));
}

#[test]
fn web_search_cards_only_link_the_exact_visible_source_address() {
    use super::super::markdown_tests::{frame, screen};
    let body = json!({"untrusted":true,"answer":"[false](https://other.test)",
         "sources":[{"url":"https://guide.test/doc","title":"[title](https://other.test)"},
         {"url":"https://guide.test/%1Bencoded"}]});
    let mut view = expanded("web_search", &body.to_string());
    view.show_scene = false;
    for width in [52, 100] {
        view.hyperlinks = false;
        let plain = screen(&frame(&view, width, 40));
        assert!(
            plain.contains("https://guide.test/doc") && !plain.contains("\x1b]8;;"),
            "{plain}"
        );
        view.hyperlinks = true;
        let linked = screen(&frame(&view, width, 40));
        assert!(
            linked.contains(
                "\x1b]8;;https://guide.test/doc\x1b\\https://guide.test/doc\x1b]8;;\x1b\\"
            ),
            "{linked}"
        );
        assert_eq!(linked.matches("\x1b]8;;").count(), 2);
        assert!(
            linked.contains("[title](https://other.test)")
                && linked.contains("[false](https://other.test)")
        );
    }
}

#[test]
fn tool_cards_reveal_omitted_lines_and_a_single_wide_utf8_line_only_on_request() {
    for body in ["first\n".repeat(12), "🐈".repeat(1001)] {
        let mut view = expanded("file_read", &format!("{body}TAIL"));
        let preview = screen(&view);
        assert!(
            preview.contains("hidden · Shift+F7 more") && !preview.contains("TAIL"),
            "{preview}"
        );
        view.key(KeyEvent::new(KeyCode::F(7), KeyModifiers::SHIFT));
        let complete = screen(&view);
        assert!(
            !complete.contains("hidden") && complete.contains("TAIL"),
            "{complete}"
        );
        view.reveal_tool_card();
        assert_eq!(screen(&view), preview);
    }
}

#[test]
fn tool_cards_diff_tokens_tabs_and_word_marks_survive_theme_and_plain_fallbacks() {
    let source = "--- before\n+++ after\n@@ -1,2 +1,2 @@\n context\n-\tlet msg = \"red\"; // same\n+\tlet msg = \"blue\"; // same\n…\n";
    let changed = ["red", "blue"].map(|word| {
        let start = source.find(word).unwrap() as u16;
        start..start + word.len() as u16
    });
    for theme_name in UiThemeName::BUILTINS {
        for depth in [theme::Depth::Rgb, theme::Depth::None] {
            for target in ["notes.rs", "unknown.zzz"] {
                let mut view = expanded("file_edit", "done");
                view.theme = Theme::new(
                    &UiConfig {
                        theme: theme_name.clone(),
                        ..Default::default()
                    },
                    depth,
                );
                let card = &mut view.tool_cards[0];
                Arc::make_mut(&mut card.card).target = Some(target.into());
                card.diff = Some(Arc::new(CheckpointDiff::Available {
                    text: source.into(),
                    truncated: false,
                    page: DiffPage {
                        changed: changed.clone().into(),
                        ..Default::default()
                    },
                }));
                let rows = lines(&view, 76);
                for (marker, word, role) in [("-    let", "red", ROSE), ("+    let", "blue", MINT)]
                {
                    let row = rows
                        .iter()
                        .find(|row| row.to_string().contains(marker))
                        .unwrap();
                    assert_eq!(row.spans.first().unwrap().style.fg, view.theme.color(role));
                    let underlined = row
                        .spans
                        .iter()
                        .filter(|span| span.style.add_modifier.contains(Modifier::UNDERLINED))
                        .map(|span| span.content.as_ref())
                        .collect::<String>();
                    assert_eq!(underlined, word);
                    for (fragment, kind) in [
                        ("let", Token::Keyword),
                        (word, Token::String),
                        ("// same", Token::Comment),
                    ] {
                        let expected = if target.ends_with(".rs") && depth != theme::Depth::None {
                            view.theme.code(kind).fg
                        } else {
                            view.theme.color(role)
                        };
                        let span = row
                            .spans
                            .iter()
                            .find(|span| span.content.contains(fragment))
                            .unwrap();
                        assert_eq!(span.style.fg, expected, "{row:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn tool_cards_only_accept_the_current_page_for_the_checked_receipt() {
    let mut view = expanded("file_write", "complete");
    view.busy = true;
    Arc::make_mut(&mut view.tool_cards[0].card).checkpoint_id = Some("receipt".into());
    let cursor = DiffCursor::default();
    let mut response = view.next_diff().unwrap();
    response.diff = CheckpointDiff::Available {
        text: "overview".into(),
        truncated: true,
        page: DiffPage {
            next: Some(cursor),
            ..Default::default()
        },
    };
    assert!(view.accept_diff(response.clone()));
    view.reveal_tool_card();
    assert!(screen(&view).contains("reading…"));
    assert!(!view.accept_diff(response.clone()));
    view.reveal_tool_card();
    let mut response = view.next_diff().unwrap();
    assert_eq!(response.cursor, Some(cursor));
    response.diff = CheckpointDiff::Available {
        text: "page".into(),
        truncated: false,
        page: DiffPage::default(),
    };
    assert!(view.accept_diff(response.clone()));
    assert!(screen(&view).contains("Shift+F7 overview"));
    view.reveal_tool_card();
    let response = view.next_diff().unwrap();
    assert_eq!(response.cursor, None);
    view.toggle_tool_card();
    assert!(!view.accept_diff(response.clone()));
    assert!(view.next_diff().is_none());
    view.toggle_tool_card();
    assert!(!view.accept_diff(response));
    assert!(view.next_diff().is_some());
}

#[test]
fn tool_cards_navigation_skips_off_page_calls_and_preserves_draft_across_resize() {
    let mut view = fixture();
    view.input = "draft remains".into();
    view.cursor = view.input.len();
    view.transcript.push(("user".into(), "prompt".into()));
    view.transcript.bind_user("plain-session", "first", "main");
    let cards = (0..36)
        .map(|index| {
            let mut card =
                (*card_fixture(if index == 35 { "absent" } else { "first" }, index + 1)).clone();
            card.id = format!("call-{index}");
            card.name = format!("tool-{index}");
            card.output = Some("large row\n".repeat(400));
            Arc::new(card)
        })
        .collect();
    view.refresh_tool_cards((cards, 0));
    for card in &mut view.tool_cards {
        card.expanded = true;
        card.show_all = true;
    }
    for (backwards, index, width) in [
        (true, 34, 80),
        (true, 33, 120),
        (false, 34, 120),
        (false, 0, 80),
    ] {
        let modifiers = if backwards {
            KeyModifiers::SHIFT
        } else {
            KeyModifiers::NONE
        };
        view.key(KeyEvent::new(KeyCode::F(6), modifiers));
        clamp_scroll(&mut view, Rect::new(0, 0, width, 24));
        assert_eq!(
            view.selected_tool_card.as_deref(),
            Some(format!("call-{index}").as_str())
        );
        let Position::Reading(anchor) = &view.transcript_navigation.position else {
            panic!("selected call not in view")
        };
        assert_eq!(Some(&anchor.item), view.tool_cards[index].anchor.as_ref());
        let mut targets = Targets::default();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, 24)).unwrap();
        terminal
            .draw(|frame| draw_with_targets(frame, &view, &mut targets))
            .unwrap();
        let (rect, id) = targets.cards.first().expect("selected header is visible");
        assert_eq!(id, &format!("call-{index}"));
        assert_eq!(
            rect.y,
            header_rows(&view, Rect::new(0, 0, width, 24)) + u16::from(view.scroll > 0)
        );
        assert_eq!(view.input, "draft remains");
    }
    view.key(KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE));
    assert!(!view.transcript_navigation.card_focus);
}
