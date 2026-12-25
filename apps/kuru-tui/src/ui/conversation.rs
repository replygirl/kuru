//! Human-owned conversation controls. The runtime owns all progression.
use super::*;

pub(super) async fn profile(harness: &mut Harness, args: &str) -> Result<DispatchOutcome> {
    if args.is_empty() {
        let mut lines = vec![format!(
            "Current profile · {}",
            harness.session.conversation_profile()
        )];
        lines.extend(
            harness
                .conversation_profiles()
                .map(|(name, description)| format!("/profile {name} · {description}")),
        );
        return Ok(DispatchOutcome::Report {
            text: lines.join("\n"),
            usage: None,
        });
    }
    harness.set_conversation_profile(args).await?;
    Ok(DispatchOutcome::Command(format!(
        "Profile: {}",
        harness.session.conversation_profile()
    )))
}

pub(super) async fn exercise(harness: &mut Harness, args: &str) -> Result<DispatchOutcome> {
    if args.is_empty() {
        let mut lines = vec![format!("Guided exercises · {}", harness.config.mode)];
        if let Some(progress) = harness.session.exercise() {
            lines.push(progress.summary());
        }
        if harness.exercises().is_empty() {
            lines.push("This mode offers no exercises.".into());
        }
        lines.extend(harness.exercises().iter().map(|program| {
            format!(
                "/exercise {} · Steps {} · Session turn limit {}",
                program.name,
                program.steps.len(),
                program.max_turns
            )
        }));
        if harness.session.running_exercise().is_some() {
            lines.push("Leave with Ctrl+Q or /exercise exit".into());
        }
        return Ok(DispatchOutcome::Report {
            text: lines.join("\n"),
            usage: None,
        });
    }
    if args == "exit" {
        harness.exit_exercise().await?;
    } else {
        harness.start_exercise(args).await?;
    }
    let progress = harness
        .session
        .exercise()
        .context("exercise state unavailable")?;
    Ok(DispatchOutcome::Command(progress.summary()))
}

/// Handle the shortcut outside ordinary submission so a draft or modal editor
/// stays intact. Any in-flight operation must have settled first. A session
/// switch that won the race cannot authorize changing the newly opened one.
pub(super) async fn leave(
    view: &mut View,
    harness: &Arc<Mutex<Harness>>,
    cancelled_session: Option<&str>,
) {
    if view.exercise.is_none() && cancelled_session.is_none() {
        view.notify("No exercise is running");
        return;
    }
    let mut harness = harness.lock().await;
    if cancelled_session.is_some_and(|id| id != harness.session.id) {
        view.notify("Session changed before exit · check the original session");
        return;
    }
    let result = if harness.session.running_exercise().is_some() {
        harness.exit_exercise().await
    } else {
        Ok(())
    };
    view.apply_runtime(project_runtime_snapshot(&harness));
    match result {
        Ok(()) => {
            if let Some(progress) = harness.session.exercise() {
                view.notify(progress.summary());
            }
        }
        Err(_) => view.notify("Exercise exit not confirmed · retry /exercise exit"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::fixture;
    use ratatui::backend::TestBackend;

    fn screen(view: &View, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, view)).unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    #[test]
    fn exercise_exit_is_available_over_controls_and_does_not_submit_the_draft() {
        let mut view = fixture();
        let key = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
        let shift = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::ALT);
        assert_eq!(view.key(key), None);
        view.input = "unfinished".into();
        view.cursor = view.input.len();
        view.profile = "brief".into();
        view.exercise = Some(kuru_runtime::ExerciseProgress {
            name: "walk".into(),
            step: "first".into(),
            repetition: 1,
            completed: 0,
            max_turns: 3,
            status: kuru_runtime::ExerciseStatus::Started,
        });
        for (width, height) in [(80, 24), (120, 38), (40, 7), (31, 6), (16, 2), (12, 1)] {
            let frame = screen(&view, width, height);
            assert!(frame.contains("Ctrl+Q"), "{width}: {frame}");
            if width >= 40 {
                assert!(frame.contains("/exercise exit"), "{width}: {frame}");
            }
            if width >= 80 {
                assert!(frame.contains("Profile brief") && frame.contains("Exercise walk"));
            }
        }
        view.profile = "a".repeat(64);
        assert!(screen(&view, 80, 24).contains(&view.profile));
        view.open_picker(Picker::Modes);
        assert!(screen(&view, 80, 24).contains("Ctrl+Q or /exercise exit"));
        assert_eq!(view.key(key).as_deref(), Some("/exercise exit"));
        assert_ne!(view.key(shift).as_deref(), Some("/exercise exit"));
        view.busy = true;
        view.picker = None;
        view.transcript_navigation.selection.keyboard = true;
        assert_eq!(view.key(key).as_deref(), Some("/exercise exit"));
        assert_eq!(view.input, "unfinished");
        view.transcript_navigation.selection.keyboard = false;
        view.input = "/exercise exit".into();
        view.cursor = view.input.len();
        assert_eq!(view.submit_input().as_deref(), Some("/exercise exit"));
        view.input = "/exercise walk".into();
        view.cursor = view.input.len();
        assert_eq!(view.submit_input(), None);
        assert_eq!(view.input, "/exercise walk");
        assert_eq!(view.queue.len(), 0);
    }
}
