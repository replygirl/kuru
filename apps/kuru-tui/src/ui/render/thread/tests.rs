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
