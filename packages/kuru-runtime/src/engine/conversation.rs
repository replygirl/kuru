use super::*;
use crate::ConversationNotice;
use kuru_core::conversation::{
    DEFAULT_PROFILE, DEFAULT_REGISTER, Exercise, MAX_TURNS, OnMiss, valid_name,
};

impl Session {
    pub fn conversation_profile(&self) -> &str {
        self.profile.as_ref().map_or(DEFAULT_PROFILE, |choice| {
            if choice.validate().is_ok() {
                choice.name()
            } else {
                "unavailable"
            }
        })
    }

    pub(super) fn conversation_change(&self, next: &Session) -> Option<Event> {
        if self.id != next.id {
            return None;
        }
        let notice = if self.profile != next.profile {
            ConversationNotice::ProfileChanged {
                name: next.conversation_profile().to_owned(),
            }
        } else if next.exercise != self.exercise {
            ConversationNotice::Exercise {
                progress: next.exercise()?.clone(),
            }
        } else if next.mode == self.mode && next.procedure != self.procedure {
            ConversationNotice::Procedure {
                progress: next.procedure()?.clone(),
            }
        } else {
            return None;
        };
        Some(
            Event::Conversation {
                actor: "pool".into(),
                notice,
            }
            .projected(),
        )
    }
}

impl Harness {
    /// Install only the immutable source catalog reviewed for this workspace.
    /// No source is selected by discovery.
    pub fn use_reviewed_profiles(&mut self, catalog: &kuru_core::PromptCatalog) {
        self.conversation_profiles = catalog.conversation_profiles();
    }

    pub fn conversation_profiles(&self) -> impl Iterator<Item = (&str, &str)> {
        self.conversation_profiles.list()
    }

    pub async fn set_conversation_profile(&mut self, name: &str) -> Result<()> {
        self.reconcile_with_refresh(false).await?;
        let mut session = self.session.clone();
        session.profile = self.conversation_profiles.select(name)?;
        let mut preferences = read_preferences(&self.memory, &self.scope).await?;
        preferences.profile.clone_from(&session.profile);
        let mut config = self.config.clone();
        config.initial_profile.clone_from(&session.profile);
        self.persist_state(
            config,
            self.topology.clone(),
            session,
            vec![self.preference_update(&preferences)?],
        )
        .await
    }

    pub(super) fn check_conversation(&self) -> Result<()> {
        self.conversation_profiles
            .instructions(self.session.profile.as_ref())?;
        if let Some((program, run)) = self.current_exercise()? {
            let progress = &run.progress;
            ensure!(
                run.declaration == declaration(self.session.mode, program)?
                    && progress.reachable(program)?
                    && run
                        .opted_in_after_turn
                        .checked_add(usize::from(progress.completed))
                        == Some(self.session.turns),
                "saved exercise changed, use /exercise exit"
            );
        }
        Ok(())
    }

    pub(super) fn conversation_instructions(&self, phase: ActorPhase) -> Result<&str> {
        match phase {
            ActorPhase::Dream | ActorPhase::Compact => Ok(DEFAULT_REGISTER),
            ActorPhase::Speak | ActorPhase::Consult | ActorPhase::Deliberate => self
                .conversation_profiles
                .instructions(self.session.profile.as_ref()),
        }
    }
}

/// A session retains the last opt-in even after exit. It carries no instruction
/// text. The mode must still supply the identical declaration on resume.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct ExerciseRun {
    opted_in_after_turn: usize,
    declaration: [u8; 32],
    progress: ExerciseProgress,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ExerciseProgress {
    pub name: String,
    pub step: String,
    pub repetition: u8,
    pub completed: u8,
    pub max_turns: u8,
    pub status: ExerciseStatus,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExerciseStatus {
    Started,
    Advanced,
    Completed,
    TurnLimit,
    ModeChanged,
    Exited,
}

impl ExerciseStatus {
    pub fn running(self) -> bool {
        matches!(self, Self::Started | Self::Advanced)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Advanced => "advanced",
            Self::Completed => "completed",
            Self::TurnLimit => "turn limit reached",
            Self::ModeChanged => "mode changed",
            Self::Exited => "exited",
        }
    }
}

impl ExerciseProgress {
    pub(super) fn initial(exercise: &Exercise) -> Result<Self> {
        Ok(Self {
            name: exercise.name.clone(),
            step: exercise
                .steps
                .first()
                .context("exercise has no steps")?
                .name
                .clone(),
            repetition: 1,
            completed: 0,
            max_turns: exercise.max_turns,
            status: ExerciseStatus::Started,
        })
    }

    // Reconstruct the unique cursor for this opt-in. Shape checks bound
    // replay to at most 64 transitions, even for malformed stored state.
    fn reachable(&self, exercise: &Exercise) -> Result<bool> {
        if !self.valid() || self.max_turns != exercise.max_turns {
            return Ok(false);
        }
        let mut progress = Self::initial(exercise)?;
        for _ in 0..self.completed {
            if !progress.status.running() {
                return Ok(false);
            }
            progress.advance(exercise)?;
        }
        Ok(&progress == self)
    }

    pub(crate) fn valid(&self) -> bool {
        use ExerciseStatus::*;
        valid_name(&self.name)
            && self.name != "exit"
            && valid_name(&self.step)
            && (1..=MAX_TURNS).contains(&self.max_turns)
            && (1..=MAX_TURNS).contains(&self.repetition)
            && match self.status {
                Started => self.completed == 0 && self.repetition == 1,
                Advanced => self.completed > 0 && self.completed < self.max_turns,
                Completed => self.completed > 0 && self.completed <= self.max_turns,
                TurnLimit => self.completed == self.max_turns,
                Exited | ModeChanged => self.completed < self.max_turns,
            }
    }

    fn describe(&self, kind: &str, status: bool) -> String {
        if !self.valid() {
            return format!("{kind} unavailable");
        }
        let label = if status {
            format!("{} · ", self.status.label())
        } else {
            String::new()
        };
        format!(
            "{kind} {} · {label}{} · {}/{} turns",
            self.name, self.step, self.completed, self.max_turns
        )
    }

    pub fn indicator(&self) -> String {
        self.describe("Exercise", false)
    }

    pub fn summary(&self) -> String {
        self.describe("Exercise", true)
    }

    pub fn procedure_indicator(&self) -> String {
        self.describe("Procedure", false)
    }

    pub fn procedure_summary(&self) -> String {
        self.describe("Procedure", true)
    }

    /// The final event keeps the step actually reached. A skipped step costs
    /// no turn and a return must land on an unconditional step, so this scan
    /// visits the remainder of the declaration at most once.
    pub(super) fn advance(&mut self, exercise: &Exercise) -> Result<()> {
        let mut steps = exercise.steps.iter();
        let current = steps
            .find(|step| step.name == self.step)
            .context("missing exercise step")?;
        self.completed = self
            .completed
            .checked_add(1)
            .context("exercise cursor overflow")?;
        let next = if self.repetition < current.repeat {
            Some((&current.name, self.repetition + 1))
        } else {
            steps.find_map(|candidate| {
                if let Some(condition) = &candidate.when
                    && self.completed < condition.after_turns
                {
                    return match &condition.otherwise {
                        OnMiss::Skip {} => None,
                        OnMiss::Return { step } => Some((step, 1)),
                    };
                }
                Some((&candidate.name, 1))
            })
        };
        self.status = match next {
            None => ExerciseStatus::Completed,
            Some(_) if self.completed >= self.max_turns => ExerciseStatus::TurnLimit,
            Some((name, repetition)) => {
                self.step.clone_from(name);
                self.repetition = repetition;
                ExerciseStatus::Advanced
            }
        };
        Ok(())
    }
}

fn declaration(mode: Mode, exercise: &Exercise) -> Result<[u8; 32]> {
    Ok(Sha256::digest(serde_json::to_vec(&(mode, exercise))?).into())
}

impl Session {
    pub fn exercise(&self) -> Option<&ExerciseProgress> {
        self.exercise.as_deref().map(|run| &run.progress)
    }

    pub fn running_exercise(&self) -> Option<&ExerciseProgress> {
        self.exercise().filter(|progress| progress.status.running())
    }

    pub(super) fn end_exercise(&mut self, reason: ExerciseStatus) {
        if let Some(run) = &mut self.exercise
            && run.progress.status.running()
        {
            run.progress.status = reason;
        }
    }
}

impl Harness {
    pub fn exercises(&self) -> &[Exercise] {
        &self.profile.exercises
    }

    pub async fn start_exercise(&mut self, name: &str) -> Result<()> {
        self.reconcile_with_refresh(false).await?;
        ensure!(
            self.session.running_exercise().is_none(),
            "an exercise is running, use /exercise exit first"
        );
        self.check_conversation()?;
        let exercise = self
            .exercises()
            .iter()
            .find(|program| program.name == name)
            .context("no such exercise in this mode, use /exercise to list choices")?;
        let mut session = self.session.clone();
        session.exercise = Some(Box::new(ExerciseRun {
            opted_in_after_turn: session.turns,
            declaration: declaration(session.mode, exercise)?,
            progress: ExerciseProgress::initial(exercise)?,
        }));
        self.persist_state(self.config.clone(), self.topology.clone(), session, vec![])
            .await
    }

    pub async fn exit_exercise(&mut self) -> Result<()> {
        self.reconcile_with_refresh(false).await?;
        ensure!(
            self.session.running_exercise().is_some(),
            "no exercise is running"
        );
        let mut session = self.session.clone();
        session.end_exercise(ExerciseStatus::Exited);
        self.persist_state(self.config.clone(), self.topology.clone(), session, vec![])
            .await
    }

    fn current_exercise(&self) -> Result<Option<(&Exercise, &ExerciseRun)>> {
        let Some(run) = self
            .session
            .exercise
            .as_deref()
            .filter(|run| run.progress.status.running())
        else {
            return Ok(None);
        };
        let exercise = self
            .exercises()
            .iter()
            .find(|program| program.name == run.progress.name)
            .context("saved exercise unavailable, use /exercise exit")?;
        Ok(Some((exercise, run)))
    }

    pub(super) fn exercise_instruction(&self, phase: ActorPhase) -> Result<Option<&str>> {
        if matches!(phase, ActorPhase::Compact | ActorPhase::Dream) {
            return Ok(None);
        }
        let Some((exercise, run)) = self.current_exercise()? else {
            return Ok(None);
        };
        let step = exercise
            .steps
            .iter()
            .find(|step| step.name == run.progress.step)
            .context("saved exercise step unavailable, use /exercise exit")?;
        Ok(Some(&step.instruction))
    }

    pub(super) fn advance_exercise(&self, next: &mut Session) -> Result<()> {
        if let Some((exercise, run)) = self.current_exercise()? {
            next.exercise
                .as_deref_mut()
                .filter(|next| **next == *run)
                .context("active exercise changed before advancing")?
                .progress
                .advance(exercise)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_exercise_never_advances_the_cursor() -> Result<()> {
        let mut program: Exercise = serde_json::from_value(serde_json::json!({
            "name": "test", "scope": "session", "max_turns": 2,
            "steps": [{"name": "first", "instruction": "Start"}]
        }))?;
        let mut cursor = ExerciseProgress::initial(&program)?;
        cursor.completed = u8::MAX;
        let before = cursor.clone();
        assert!(cursor.advance(&program).is_err());
        assert_eq!(cursor, before);
        program.steps.clear();
        assert!(ExerciseProgress::initial(&program).is_err());
        assert!(cursor.advance(&program).is_err());
        assert_eq!(cursor, before);
        Ok(())
    }
}
