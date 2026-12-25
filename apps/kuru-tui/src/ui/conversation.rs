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

pub(super) async fn procedure(harness: &mut Harness, args: &str) -> Result<DispatchOutcome> {
    match args {
        "" => harness.refresh_procedure().await?,
        "stop" => harness.stop_procedure().await?,
        _ => anyhow::bail!("usage: /procedure [stop]"),
    }
    let mut text = match harness.session.procedure() {
        Some(progress) => progress.procedure_summary(),
        None => "This mode has no internal procedure.".into(),
    };
    if harness.session.running_procedure().is_some() {
        if harness.session.running_exercise().is_some() {
            text.push_str("\nPaused during this exercise · /procedure stop");
        } else {
            text.push_str("\nShared across sessions · Ctrl+Q or /procedure stop");
        }
    }
    Ok(DispatchOutcome::Report { text, usage: None })
}

#[derive(Clone, Copy)]
pub(super) enum Program {
    Exercise,
    Procedure,
}

impl Program {
    pub(super) fn requested_exit(request: commands::CommandRequest<'_>) -> Option<Self> {
        match (request.id, request.args) {
            (CommandId::Exercise, "exit") => Some(Self::Exercise),
            (CommandId::Procedure, "stop") => Some(Self::Procedure),
            _ => None,
        }
    }

    pub(super) fn present(self, view: &View) -> bool {
        match self {
            Self::Exercise => view.exercise.is_some(),
            Self::Procedure => view.procedure.is_some(),
        }
    }

    pub(super) fn exit(self) -> &'static str {
        match self {
            Self::Exercise => "/exercise exit",
            Self::Procedure => "/procedure stop",
        }
    }

    pub(super) fn indicator(self, view: &View) -> String {
        match self {
            Self::Exercise => view.exercise.as_ref().map(|p| p.indicator()),
            Self::Procedure => view.procedure.as_ref().map(|p| p.procedure_indicator()),
        }
        .unwrap_or_default()
    }
}

impl View {
    pub(super) fn active_program(&self) -> Option<Program> {
        [Program::Exercise, Program::Procedure]
            .into_iter()
            .find(|kind| kind.present(self))
    }
}

/// Handle the shortcut before submission so a draft or modal editor stays
/// intact. A session or mode switch that won the race cannot authorize a
/// change in the newly opened scope.
pub(super) async fn leave(
    view: &mut View,
    harness: &Arc<Mutex<Harness>>,
    program: Program,
    cancelled_scope: Option<(&str, &str)>,
) {
    if !program.present(view) && cancelled_scope.is_none() {
        view.notify(match program {
            Program::Exercise => "No exercise is running",
            Program::Procedure => "No procedure is running",
        });
        return;
    }
    let mut harness = harness.lock().await;
    if cancelled_scope.is_some_and(|(id, mode)| {
        id != harness.session.id || mode != harness.config.mode.to_string()
    }) {
        view.notify("Session or mode changed before exit · check the original session");
        return;
    }
    let result = match program {
        Program::Exercise if harness.session.running_exercise().is_some() => {
            harness.exit_exercise().await
        }
        Program::Exercise => Ok(()),
        Program::Procedure => Box::pin(harness.stop_procedure()).await,
    };
    view.apply_runtime(project_runtime_snapshot(&harness));
    if result.is_err() {
        view.notify(format!("Exit not confirmed · retry {}", program.exit()));
        return;
    }
    let status = match program {
        Program::Exercise => harness.session.exercise().map(|p| p.summary()),
        Program::Procedure => harness.session.procedure().map(|p| p.procedure_summary()),
    };
    if let Some(summary) = status {
        view.notify(summary);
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
    fn procedure_stop_preserves_the_draft_and_defers_to_a_personal_exercise() {
        let mut view = fixture();
        let key = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
        view.procedure = Some(kuru_runtime::ExerciseProgress {
            name: "review".into(),
            step: "open".into(),
            repetition: 1,
            completed: 0,
            max_turns: 5,
            status: kuru_runtime::ExerciseStatus::Started,
        });
        view.input = "unfinished".into();
        view.cursor = view.input.len();
        for (width, height) in [(80, 24), (120, 36), (40, 7), (12, 1)] {
            let screen = screen(&view, width, height);
            assert!(screen.contains("Ctrl+Q"), "{screen}");
            if width >= 40 {
                assert!(screen.contains("/procedure stop"), "{screen}");
            }
            if width >= 80 {
                assert!(screen.contains("Procedure review · open"), "{screen}");
            }
        }
        view.open_picker(Picker::Modes);
        assert!(screen(&view, 80, 24).contains("Ctrl+Q or /procedure stop"));
        assert_eq!(view.key(key).as_deref(), Some("/procedure stop"));
        assert_eq!(view.input, "unfinished");
        view.exercise = view.procedure.clone();
        assert_eq!(view.key(key).as_deref(), Some("/exercise exit"));
        view.exercise = None;
        view.picker = None;
        view.busy = true;
        assert_eq!(view.key(key).as_deref(), Some("/procedure stop"));
        assert_eq!(view.input, "unfinished");
        for (command, allowed) in [("/procedure", false), ("/procedure stop", true)] {
            view.input = command.into();
            view.cursor = view.input.len();
            assert_eq!(view.submit_input().as_deref(), allowed.then_some(command));
        }
        assert_eq!(view.queue.len(), 0);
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
