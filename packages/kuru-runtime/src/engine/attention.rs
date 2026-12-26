//! Procedures share a deterministic cursor across a mode's sessions. Each
//! completed ordinal joins the existing turn checkpoint. Writers completing
//! the same ordinal write identical values, even if one returns much later.
use super::*;
use crate::ConversationNotice;
use kuru_core::{FacingDecision, attention::Priority, conversation::Exercise};

fn key(scope: &str, profile: &ModeProfile) -> Result<String> {
    let digest = fingerprint(&serde_json::to_vec(&*profile.attention)?);
    Ok(format!("{scope}/{}/procedure/{digest}", profile.mode))
}

pub(super) async fn load(
    memory: &MemoryStore,
    scope: &str,
    profile: &ModeProfile,
) -> Result<Option<Box<ExerciseProgress>>> {
    let Some(program) = &profile.attention.procedure else {
        return Ok(None);
    };
    let prefix = key(scope, profile)?;
    let mut keys = (1..=program.max_turns)
        .map(|n| format!("{prefix}/{n}"))
        .collect::<Vec<_>>();
    keys.push(format!("{prefix}/stop"));
    let rows = memory.get_many(&keys).await?;
    ensure!(
        rows.len() == keys.len() && rows.iter().zip(&keys).all(|((name, _), key)| name == key),
        "incomplete procedure snapshot"
    );
    let progress = replay(program, rows.into_iter().map(|(_, value)| value).collect())?;
    Ok(Some(Box::new(progress)))
}

fn replay(program: &Exercise, mut rows: Vec<Option<Value>>) -> Result<ExerciseProgress> {
    let stopped = rows
        .pop()
        .context("missing procedure stop")?
        .map(serde_json::from_value::<u8>)
        .transpose()?;
    let mut progress = ExerciseProgress::initial(program)?;
    let mut at_stop = None;
    let mut gap = false;
    for entry in rows {
        if entry.is_none() {
            gap = true;
            continue;
        }
        ensure!(
            !gap && entry == Some(Value::Bool(true)) && progress.status.running(),
            "unreachable procedure completion"
        );
        // The stop records the observed cursor. A sibling may finish work
        // before that write settles. Validate even those later markers.
        if stopped == Some(progress.completed) {
            at_stop = Some(progress.clone());
        }
        progress.advance(program)?;
    }
    if let Some(completed) = stopped {
        if let Some(seen) = at_stop {
            progress = seen;
        }
        ensure!(
            progress.status.running() && completed == progress.completed,
            "invalid procedure stop"
        );
        progress.status = ExerciseStatus::Exited;
    }
    Ok(progress)
}

impl Session {
    pub fn procedure(&self) -> Option<&ExerciseProgress> {
        self.procedure.as_deref()
    }

    pub fn running_procedure(&self) -> Option<&ExerciseProgress> {
        self.procedure()
            .filter(|progress| progress.status.running())
    }
}

impl Harness {
    /// Consult the same snapshot as admission when the person requests
    /// status between turns. An idle terminal need not poll a sibling.
    pub async fn refresh_procedure(&mut self) -> Result<()> {
        self.reconcile_with_refresh(false).await?;
        self.session.procedure = load(&self.memory, &self.scope, &self.profile).await?;
        Ok(())
    }

    pub async fn stop_procedure(&mut self) -> Result<()> {
        self.refresh_procedure().await?;
        let mut session = self.session.clone();
        let progress = session
            .procedure
            .as_mut()
            .context("no procedure in this mode")?;
        if !progress.status.running() {
            return Ok(());
        }
        progress.status = ExerciseStatus::Exited;
        let update = (
            format!("{}/stop", key(&self.scope, &self.profile)?),
            json!(progress.completed),
        );
        self.persist_state(
            self.config.clone(),
            self.topology.clone(),
            session,
            vec![update],
        )
        .await
    }

    pub(super) fn prioritize(
        &self,
        decision: &mut FacingDecision,
        candidates: &BTreeSet<String>,
        activation: &BTreeMap<String, f64>,
    ) -> Result<Option<Box<ConversationNotice>>> {
        let Some(order) = &self.profile.attention.order else {
            return Ok(None);
        };
        let step = if let Some(progress) = self.session.running_procedure() {
            Some(
                self.profile
                    .attention
                    .procedure
                    .as_ref()
                    .and_then(|program| {
                        program.steps.iter().find(|step| step.name == progress.step)
                    })
                    .context("unknown procedure step")?
                    .instruction
                    .as_str(),
            )
        } else {
            None
        };
        let Some((matter, rule)) = order.select(candidates, activation, step) else {
            return Ok(None);
        };
        let strongest = activation.iter().max_by(|(a, left), (b, right)| {
            left.total_cmp(right)
                .then_with(|| (*a == &decision.speaker).cmp(&(*b == &decision.speaker)))
        });
        let leader = strongest.map_or(&decision.speaker, |(id, _)| id);
        let leading = order
            .matters
            .iter()
            .find(|item| &item.part == leader)
            .map(|item| item.name.clone());
        *decision = FacingDecision {
            speaker: matter.part.clone(),
            public_rule: rule.label(),
            reason: rule.label(),
        };
        Ok(Some(Box::new(ConversationNotice::Priority {
            matter: matter.name.clone(),
            leading,
            rule,
        })))
    }

    pub(super) fn advance_procedure(
        &self,
        session: &mut Session,
    ) -> Result<Option<(String, Value)>> {
        if !matches!(self.activation.matter, Some((_, Priority::Procedure))) {
            return Ok(None);
        }
        let progress = session
            .procedure
            .as_mut()
            .context("missing procedure cursor")?;
        let program = self
            .profile
            .attention
            .procedure
            .as_ref()
            .context("missing procedure")?;
        progress.advance(program)?;
        let ordinal = format!(
            "{}/{}",
            key(&self.scope, &self.profile)?,
            progress.completed
        );
        Ok(Some((ordinal, Value::Bool(true))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_a_contiguous_prefix_and_stop_keeps_the_seen_step() -> Result<()> {
        let plan: Exercise = serde_json::from_value(json!({
            "name":"work","scope":"shared","max_turns":3,
            "steps":[{"name":"open","instruction":"matter","repeat":2}]
        }))?;
        let mark = Some(Value::Bool(true));
        let stopped = replay(
            &plan,
            vec![mark.clone(), mark.clone(), None, Some(json!(0))],
        )?;
        assert_eq!(
            (stopped.status, stopped.completed),
            (ExerciseStatus::Exited, 0)
        );
        for fault in [
            vec![mark.clone(), None, mark.clone(), None],
            vec![None, mark.clone(), None, None],
            vec![Some(json!(false)), None, None, None],
            vec![mark.clone(), mark.clone(), mark.clone(), None],
            vec![mark, None, None, Some(json!(2))],
        ] {
            assert!(replay(&plan, fault).is_err());
        }
        Ok(())
    }
}
