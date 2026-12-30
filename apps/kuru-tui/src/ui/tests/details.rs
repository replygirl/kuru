use super::message_selection::{click, paint, row};
use super::*;

fn exchange_view() -> View {
    let mut view = fixture();
    let mut newest = turn_read_page(2, Some("b"), None);
    newest
        .records
        .extend(turn_read_page(1, Some("a"), None).records);
    for entry in &mut newest.records {
        let PublicTranscriptEntry::Turn { record } = entry else {
            unreachable!()
        };
        record.user_entry = Some(Message::text("user", format!("prompt-{}", record.turn_id)));
        record.admitted_at_unix_ms = Some(3_660_000);
    }
    view.parts = vec![
        ("a".into(), "Same · first".into()),
        ("b".into(), "Same · second".into()),
        ("c".into(), "Silent · listener".into()),
    ];
    view.focus = Some("c".into());
    install_public_read(&mut view, PublicReadKind::Newest, Ok(newest));
    view.completion_metadata.insert(
        view.transcript.items[1].id.clone(),
        "19 input tokens · 8 output tokens".into(),
    );
    view.paste("draft intact");
    view
}

#[test]
fn inspection_uses_the_exact_number_speaker_and_activity_for_both_layouts() {
    for width in [80, 120] {
        let mut view = exchange_view();
        let before = view.transcript.clone();
        let rows = paint(&mut view, width, 32);
        let y = row(&rows, "01:01Z");
        assert!(rows[usize::from(y)].contains("01  01:01Z"));
        let targets = view.targets.exchanges.clone();
        let hits = targets
            .into_iter()
            .filter(|(_, t, _)| t.number == Some(1))
            .collect::<Vec<_>>();
        assert_eq!(hits.len(), 3, "{}", rows.join("\n"));
        for (area, _, _) in hits {
            assert!(click(&mut view, area.x, area.y));
            let rows = paint(&mut view, width, 32);
            let pane = view.targets.detail;
            let detail = rows[usize::from(pane.y)..usize::from(pane.bottom())].join("\n");
            for marker in [
                "Turn 01",
                "01:01Z",
                "Same",
                "prompt-1",
                "answer-1",
                "19 input tokens",
                "Esc close",
            ] {
                assert!(detail.contains(marker), "{marker} in {detail}");
            }
            assert!(!detail.contains("answer-2"));
            assert!(view.transcript_navigation.selection.message.is_some());
            assert!(!click(&mut view, pane.x, pane.y + 1));
            let close = view.targets.close_detail;
            assert!(click(&mut view, close.x, close.y));
            assert!(view.detail.is_none());
            paint(&mut view, width, 32);
            assert_eq!(view.transcript, before);
            assert_eq!(view.input, "draft intact");
        }
    }
}

#[test]
fn inspection_rejects_old_projections_and_does_not_cross_modal_input() {
    let mut view = exchange_view();
    paint(&mut view, 120, 32);
    let area = view.targets.exchanges[0].0;
    view.open_picker(Picker::Models);
    assert!(!click(&mut view, area.x, area.y));
    assert!(view.detail.is_none());
    view.key(key(KeyCode::Esc));
    paint(&mut view, 120, 32);
    view.transcript.items[0].projection = uuid::Uuid::new_v4();
    assert!(!click(&mut view, area.x, area.y));
    paint(&mut view, 120, 32);
    view.terminal_event(TerminalEvent::Resize(60, 14));
    assert!(!click(&mut view, area.x, area.y));
    assert!(view.detail.is_none());
    assert_eq!(view.input, "draft intact");
}

#[test]
fn inspection_sidebar_disambiguates_names_and_relationships_without_changing_focus() {
    let mut view = exchange_view();
    let before = view.transcript.clone();
    for (index, expected) in [(0, "answer-1"), (1, "answer-2"), (2, "No public reply")] {
        paint(&mut view, 120, 40);
        let line = view.targets.parts[index].0;
        assert!(click(&mut view, line.x, line.y));
        let rows = paint(&mut view, 120, 40);
        let pane = view.targets.detail;
        let detail = rows[usize::from(pane.y)..usize::from(pane.bottom())].join("\n");
        assert!(detail.contains(expected), "{detail}");
        assert!(rows[usize::from(line.y)].contains("▌"));
        assert!(view.inspecting_part(&view.parts[index].0));
        assert_eq!(view.focus.as_deref(), Some("c"));
        assert_eq!(view.transcript, before);
        assert_eq!(view.input, "draft intact");
    }
    view.key(key(KeyCode::Esc));
    assert!(view.detail.is_none());
    view.relationships.push(Relationship {
        id: "team".into(),
        kind: kuru_core::RelationshipKind::Alliance,
        members: vec!["b".into(), "a".into()],
    });
    install_public_read(
        &mut view,
        PublicReadKind::Newest,
        Ok(turn_read_page(4, Some("team"), None)),
    );
    assert!(view.inspect_part("a".into()));
    row(&paint(&mut view, 120, 35), "answer-4");
    assert!(view.inspect_part("a".into()));
    assert!(view.detail.is_none());
    assert!(!view.inspect_part("unknown".into()));
}

#[test]
fn inspection_reads_older_public_contributions_without_installing_the_page() {
    let mut view = exchange_view();
    let cursor = public_read_cursor(1);
    let page = turn_read_page(3, Some("b"), Some(cursor.clone()));
    install_public_read(&mut view, PublicReadKind::Newest, Ok(page));
    let before = view.transcript.clone();
    view.inspect_part("c".into());
    let (old, _) = view.contribution_read().unwrap();
    view.inspect_part("a".into());
    let (current, previous) = view.contribution_read().unwrap();
    assert_eq!(previous, Some(cursor));
    let earlier = turn_read_page(2, Some("a"), None);
    install_public_read(&mut view, old, Ok(earlier.clone()));
    assert!(view.contribution_read().is_some());
    install_public_read(&mut view, current, Ok(earlier));
    assert!(view.contribution_read().is_none());
    row(&paint(&mut view, 120, 35), "answer-2");
    assert_eq!(view.transcript, before);
    view.inspect_part("c".into());
    let (kind, _) = view.contribution_read().unwrap();
    let mut other = turn_read_page(1, Some("c"), None);
    other.session_id = "other".into();
    install_public_read(&mut view, kind, Ok(other));
    row(&paint(&mut view, 120, 35), "Public reply unavailable");
    view.inspect_part("a".into());
    let (kind, _) = view.contribution_read().unwrap();
    install_public_read(&mut view, kind, Err(anyhow::anyhow!("private diagnostic")));
    let rows = paint(&mut view, 120, 35);
    row(&rows, "Public reply unavailable");
    assert!(!rows.join("\n").contains("private diagnostic"));
    assert_eq!(view.transcript, before);
    view.select_session("changed".into());
    assert!(view.detail.is_none() && view.targets.parts.is_empty());
}

#[test]
fn inspection_keeps_active_roles_and_boundaries_visible() {
    let mut view = exchange_view();
    let long = format!("{}first\n{}tail", "猫 ".repeat(26), "more ".repeat(2000));
    view.transcript.push_speaker(("Same".into(), long), "b");
    view.busy = true;
    view.part_activity.insert("b".into(), "active".into());
    assert!(view.inspect_part("b".into()));
    let rows = paint(&mut view, 120, 35);
    let panel = view.targets.detail;
    assert_eq!(panel.height, 6);
    let text = rows[usize::from(panel.y)..usize::from(panel.bottom())].join("\n");
    assert!(
        text.contains("first") && text.contains("…") && !text.contains("tail"),
        "{text}"
    );
    assert!(view.key(key(KeyCode::Esc)).is_none());
    assert!(view.busy && view.detail.is_none());
    assert_eq!(view.input, "draft intact");
    view.apply_runtime(runtime_snapshot());
    assert!(view.targets.parts.is_empty());
}

#[test]
fn inspection_clears_a_replaced_exchange_without_reusing_its_slot() {
    let mut view = exchange_view();
    paint(&mut view, 120, 40);
    let area = view.targets.exchanges[0].0;
    assert!(click(&mut view, area.x, area.y));
    assert!(view.detail.is_some());
    install_public_read(
        &mut view,
        PublicReadKind::Newest,
        Ok(turn_read_page(9, Some("a"), None)),
    );
    paint(&mut view, 120, 40);
    assert!(view.detail.is_none() && view.targets.detail.is_empty());
    let area = view.targets.exchanges[0].0;
    assert!(click(&mut view, area.x, area.y));
    assert!(click(&mut view, area.x, area.y));
    assert!(view.detail.is_none());
}
