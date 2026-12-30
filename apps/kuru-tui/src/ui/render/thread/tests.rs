use super::*;
use crate::ui::tests::{card_fixture, fixture, runtime_snapshot};
use ratatui::{Terminal, backend::TestBackend};
use std::sync::Arc;

fn with_calls(count: u64) -> View {
    let mut view = fixture();
    view.show_scene = false;
    view.transcript
        .push(("user".into(), "Read this before replying.".into()));
    view.transcript.bind_user(&view.session, "example", "main");
    let calls = (1..=count)
        .map(|i| {
            let mut card = (*card_fixture("example", i)).clone();
            card.id = format!("call-{i}");
            card.name = format!("read-{i}");
            card.actor_id = view.parts[0].0.clone();
            card.state = kuru_runtime::ToolCardState::Settled(kuru_runtime::ToolOutcome::Ok);
            card.output = Some("A short reading.".into());
            Arc::new(card)
        })
        .collect();
    view.refresh_tool_cards((calls, 0));
    view.transcript
        .push_speaker(("Self".into(), "Final answer".into()), &view.parts[0].0);
    view.transcript
        .bind_answer(&view.session, "example", "main");
    view
}

fn screen(view: &mut View, width: u16, height: u16) -> (Vec<String>, Targets) {
    clamp_scroll(view, Rect::new(0, 0, width, height));
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let mut targets = Targets::default();
    terminal
        .draw(|frame| draw_with_targets(frame, view, &mut targets))
        .unwrap();
    let lines = terminal
        .backend()
        .buffer()
        .content
        .chunks_exact(usize::from(width))
        .map(|row| row.iter().map(|cell| cell.symbol()).collect())
        .collect();
    (lines, targets)
}

#[test]
fn follow_tail_keeps_the_answer_visible_after_many_calls() {
    for width in [80, 120, 144] {
        let mut view = with_calls(18);
        let (lines, targets) = screen(&mut view, width, 20);
        assert!(
            lines.iter().any(|line| line.contains("Final answer")),
            "{lines:#?}"
        );
        assert!(!targets.cards.is_empty());
        for i in 1..=18 {
            view.select_tool_card(false);
            let (lines, targets) = screen(&mut view, width, 20);
            let (header, _) = targets
                .cards
                .iter()
                .find(|(_, id)| id == &format!("call-{i}"))
                .unwrap();
            assert!(lines[usize::from(header.y)].contains(&format!("▸ read-{i} ")));
        }
        view.toggle_tool_card();
        let (lines, _) = screen(&mut view, width, 24);
        assert!(
            lines.iter().any(|line| line.contains("A short reading.")),
            "{lines:#?}"
        );
    }
}

#[test]
fn text_offset_stays_in_the_original_message_after_reflow() {
    let mut view = fixture();
    view.transcript
        .push(("user".into(), "padded word ".repeat(132)));
    view.transcript
        .push(("assistant".into(), "Different message".into()));
    for i in 0..40 {
        view.transcript.push(("kuru".into(), i.to_string()));
    }
    let first = view.transcript.item_id(0).unwrap().clone();
    let anchor = Anchor::text(first, 25);
    view.transcript_navigation.position = Position::Reading(anchor.clone());
    for width in [54, 210, 80, 144] {
        let (lines, targets) = screen(&mut view, width, 26);
        let top = usize::from(header_rows(&view, Rect::new(0, 0, width, 26))) + 1;
        assert!(lines[top].contains("word"), "{width}: {lines:#?}");
        assert_eq!(
            view.transcript_navigation.position,
            Position::Reading(anchor.clone())
        );
        assert!(targets.cards.is_empty());
    }
}

#[test]
fn divider_and_tool_rows_are_reachable_one_at_a_time() {
    let mut view = with_calls(2);
    view.transcript
        .push(("kuru".into(), "Another record".into()));
    let mut cache = Conversation::default();
    for width in [80, 120, 144, 214] {
        cache.layout(&view, Columns::new(Rect::new(0, 0, width, 37)));
        for row in 0..cache.footer.end() {
            let source = cache.anchor_at(&view, row).unwrap();
            assert_eq!(
                cache.offset(&view.transcript, &source),
                row,
                "{width}: {source:?}"
            );
        }
    }
}

#[test]
fn matching_widths_still_remeasure_inline_and_sidebar_calls_on_resize() {
    // A 29-column window and the sidebar at 109 both leave 27 cells
    // for a call. Only the sidebar splits caller and result onto new rows.
    let mut view = with_calls(2);
    for width in [29, 109, 29] {
        let (lines, targets) = screen(&mut view, width, 42);
        assert_eq!(targets.cards.len(), 2, "{width}: {lines:#?}");
        for (number, (header, _)) in targets.cards.iter().enumerate() {
            assert!(
                lines[usize::from(header.y)].contains(&format!("read-{}", number + 1)),
                "{width}: {header:?} points at the wrong call in {lines:#?}"
            );
        }
    }
}

#[test]
fn rail_remeasures_caller_names_and_tracks_clicks_across_folding() {
    let mut view = with_calls(2);
    let mut old = runtime_snapshot();
    old.parts[0].1 = "A · self".into();
    view.apply_runtime(old);
    let (_, before) = screen(&mut view, 140, 32);
    let mut new = runtime_snapshot();
    new.parts[0].1 = "Restorer-delta · self".into();
    view.apply_runtime(new);
    let (lines, after) = screen(&mut view, 140, 32);
    assert_eq!(after.cards.len(), 2);
    assert!(after.cards[1].0.y > before.cards[1].0.y);
    let header = after.cards[1].0;
    assert!(
        lines[usize::from(header.y)].contains("read-2"),
        "{lines:#?}"
    );
    assert!(header.x > 100);
    view.targets = after;
    assert!(view.click(header.x, header.y));
    assert_eq!(view.selected_tool_card.as_deref(), Some("call-2"));
    assert!(view.tool_cards[1].expanded);
    let (lines, targets) = screen(&mut view, 140, 32);
    let header = targets.cards[1].0;
    assert!(header.x < 10);
    assert!(lines[usize::from(header.y)].contains("▸ read-2"));
}

#[test]
fn a_banner_alone_never_registers_obscured_click_targets() {
    let mut view = with_calls(1);
    view.transcript.local_omitted = 1;
    let mut terminal = Terminal::new(TestBackend::new(90, 1)).unwrap();
    let mut targets = Targets::default();
    terminal
        .draw(|frame| draw_conversation(frame, &view, frame.area(), &mut targets))
        .unwrap();
    assert!(targets.messages.is_empty() && targets.cards.is_empty());
}

#[test]
fn only_associated_messages_pair_and_keep_their_public_source() {
    let mut view = with_calls(0);
    view.transcript.items[0].admitted_at_unix_ms = Some(34_560_000);
    let (lines, targets) = screen(&mut view, 144, 28);
    assert_eq!(targets.messages[0].0.y, targets.messages[1].0.y);
    assert!(
        lines
            .iter()
            .any(|line| line.contains("02  09:36Z") && line.contains("◆ Self"))
    );
    view.transcript
        .bind_answer(&view.session, "different", "main");
    let (_, targets) = screen(&mut view, 144, 28);
    assert!(targets.messages[0].0.bottom() <= targets.messages[1].0.y);
}

#[test]
fn navigation_uses_free_sidebar_rows_without_displacing_tool_results() {
    let mut view = with_calls(1);
    let (lines, _) = screen(&mut view, 144, 24);
    assert!(
        lines
            .iter()
            .any(|line| line.contains("Tool cards · F6 next"))
    );
    view.transcript
        .push(("kuru".into(), "A note after the answer.".into()));
    let (lines, targets) = screen(&mut view, 144, 24);
    let header = targets.cards[0].0;
    let result = usize::from(header.y) + 1;
    assert!(lines[result].contains("Complete"));
    let start = lines
        .iter()
        .position(|line| line.contains(SIDE_KEYS[0]))
        .unwrap();
    assert!(start > result && lines[start + 1].contains(SIDE_KEYS[1]));
    assert!(
        lines[start]
            .chars()
            .skip(usize::from(header.x))
            .collect::<String>()
            .contains(SIDE_KEYS[0])
    );

    view.tool_cards_omitted = 1;
    let (lines, _) = screen(&mut view, 144, 24);
    assert!(
        lines
            .iter()
            .any(|line| line.contains("Tool cards · F6 next"))
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains("1 older details unavailable"))
    );
}

#[test]
fn long_identifiers_get_a_full_row_until_they_fit_in_the_prompt_column() {
    let mut view = fixture();
    let path = "src/components/commons/permissions-panel.rs";
    view.transcript.push(("user".into(), path.into()));
    view.transcript.bind_user(&view.session, "file", "main");
    view.transcript
        .push(("assistant".into(), "An answer".into()));
    view.transcript.bind_answer(&view.session, "file", "main");
    for width in [144, 228, 120, 144] {
        let (lines, targets) = screen(&mut view, width, 24);
        assert!(lines.iter().any(|line| line.contains(path)));
        assert_eq!(
            targets.messages[0].0.y == targets.messages[1].0.y,
            width == 228
        );
    }
}

#[test]
fn live_work_stays_with_its_own_prompt_after_local_history_eviction() {
    let mut view = fixture();
    view.busy = true;
    view.transcript.push(("user".into(), "Hello".into()));
    view.transcript.bind_user(&view.session, "current", "main");
    view.transcript.local_omitted = 1;
    let mut cache = Conversation::default();
    for (turn, visible) in [("current", true), ("other", false)] {
        view.active_transcript_turn = Some((turn.into(), "main".into()));
        cache.layout(&view, Columns::new(Rect::new(0, 0, 144, 26)));
        let group = &cache.groups[0];
        assert_eq!(group.live.is_some(), visible);
        assert_eq!(group.number, visible.then_some(view.turns + 1));
        for width in [80, 144] {
            let (lines, _) = screen(&mut view, width, 26);
            assert_eq!(lines.iter().any(|row| row.starts_with("│ Hello")), visible);
        }
    }
}

#[test]
fn prompt_fold_counts_wrapped_rows_and_reuses_measurements_through_resizes() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    let mut view = fixture();
    view.show_scene = false;
    view.paste("draft 猫");
    for turn in ["first", "second"] {
        let prompt = format!("{turn}\n{}\nend-{turn}", "word ".repeat(180));
        view.transcript.push(("user".into(), prompt));
        view.transcript.bind_user(&view.session, turn, "main");
        view.transcript
            .push(("assistant".into(), format!("reply-{turn}")));
        view.transcript.bind_answer(&view.session, turn, "main");
    }
    for (width, height) in [(80, 36), (140, 30), (188, 60), (80, 36)] {
        let (lines, targets) = screen(&mut view, width, height);
        let shown = lines.join("\n");
        assert!(
            shown.contains("reply-second") && !shown.contains("end-second"),
            "{shown}"
        );
        assert_eq!(targets.prompts.len(), 2, "{shown}");
        let measured = CHAT.with_borrow(|cache| cache.messages[0].measurements);
        assert_eq!(screen(&mut view, width, height).0, lines);
        CHAT.with_borrow(|cache| {
            let msg = &cache.messages[0];
            assert_eq!(msg.measurements, measured, "steady redraw at {width}");
            let hidden = msg.full_height - msg.body.height + 1;
            assert!(
                shown.contains(&format!("Alt+8  +{hidden} lines")),
                "{shown}"
            );
            assert_eq!(msg.fold, Some(hidden));
            assert_eq!(msg.anchor_row(msg.body.end() - 1), Some(ReadRow::Fold));
        });
        view.targets = targets;
        let button = view.targets.prompts[0].0;
        assert!(view.click(button.x, button.y));
        let (lines, targets) = screen(&mut view, width, height);
        let shown = lines.join("\n");
        assert!(
            shown.contains("first") && !shown.contains("end-second"),
            "{shown}"
        );
        assert!(
            view.transcript_navigation
                .expanded_prompts
                .contains(&view.transcript.items[0].id)
        );
        assert_eq!(view.transcript_navigation.expanded_prompts.len(), 1);
        view.targets = targets;
        let message = view.targets.messages[0].0;
        assert!(view.click(message.x, message.y));
        view.key(KeyEvent::new(KeyCode::Char('8'), KeyModifiers::ALT));
        assert!(view.transcript_navigation.expanded_prompts.is_empty());
        view.jump_to_latest();
    }
    assert_eq!(view.input, "draft 猫");
    let old = view.targets.prompts[0].0;
    view.transcript = vec![("user".into(), "unrelated".into())].into();
    assert!(!view.click(old.x, old.y));
    assert!(screen(&mut view, 80, 24).1.prompts.is_empty());
}

#[test]
fn latest_releases_the_reading_anchor_and_follows_new_activity() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    let mut view = fixture();
    view.show_scene = false;
    view.paste("draft with spaces");
    view.transcript.push((
        "assistant".into(),
        format!("{}last answer", "earlier\n".repeat(90)),
    ));
    for mouse in [false, true] {
        view.transcript_navigation.scroll(-23);
        let (lines, targets) = screen(&mut view, 80, 24);
        assert!(!lines.join("\n").contains("last answer"));
        let latest = targets.latest;
        assert!(!latest.is_empty());
        view.targets = targets;
        if mouse {
            assert!(view.click(latest.x, latest.y));
        } else {
            view.key(KeyEvent::new(KeyCode::PageDown, KeyModifiers::CONTROL));
        }
        let (lines, targets) = screen(&mut view, 80, 24);
        assert!(lines.join("\n").contains("last answer"));
        assert!(targets.latest.is_empty());
        assert_eq!(view.transcript_navigation.position, Position::FollowTail);
        assert!(!view.transcript_navigation.newest_needed);
        assert_eq!(view.input, "draft with spaces");
    }
    view.transcript
        .push(("assistant".into(), "new activity".into()));
    assert!(
        screen(&mut view, 80, 24)
            .0
            .join("\n")
            .contains("new activity")
    );
}
