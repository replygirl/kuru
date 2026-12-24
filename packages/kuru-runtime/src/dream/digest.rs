//! At most one extra, tool-free completion per admitted dream participant.
//! The selection and the answer remain on that participant's candidate.
use super::*;
use crate::prompts;
use kuru_memory::ActorMemory;

impl Harness {
    pub(super) async fn digest_notes(
        &mut self,
        actor: &ActorMemory,
        candidate: &Candidate,
        topology: &Topology,
        cancellation: &CancellationToken,
    ) -> Result<bool> {
        if self.is_agent_conversation() || self.session.id.starts_with("mcp-") {
            return Ok(false);
        }
        cancellation.check()?;
        let id = actor.grant().request().actor;
        let memory = candidate.view();
        let observation = cancellation
            .wait(self.digest_observation(&memory, id))
            .await?;
        let active = if actor.grant().personal_notes() {
            let Some(active) = self.personal_for(actor.grant(), topology) else {
                return Ok(false);
            };
            cancellation
                .wait(active.check_recipient(self.provider.as_ref()))
                .await?;
            Some(active)
        } else {
            None
        };
        let branch = match self.companion.as_deref() {
            Some(Companion::Writing(branch)) => Some(branch),
            Some(_) => anyhow::bail!("personal dream already sealed"),
            None => None,
        };
        let Some(draft) = cancellation
            .wait(actor.prepare_digest(
                observation.as_ref().map(|cue| cue.code.as_str()),
                active.as_ref().map(|a| (&a.access, branch)),
            ))
            .await?
        else {
            return Ok(false);
        };
        let records = serde_json::to_string(draft.records())?;
        let input = user(&prompts::digest_request(&records));
        let (answer, writer) =
            Box::pin(self.ask_for_digest(&memory, topology, id, input, cancellation)).await?;
        cancellation.check()?;
        if answer.trim().is_empty() {
            return Ok(false);
        }
        let answer = crate::actor::truncate_text(&answer, 8192);
        let attributed = actor.authored(&writer)?;
        let operation = self.operation_id.clone();
        let personal = if let Some(active) = &active {
            cancellation
                .wait(active.check_recipient(self.provider.as_ref()))
                .await?;
            let branch = self.companion_for(active, candidate).await?;
            Some((&active.access, branch))
        } else {
            None
        };
        cancellation.check()?;
        attributed
            .record_digest(draft, &operation, &answer, personal)
            .await?;
        cancellation.check()?;
        if let Some(development::DigestObservation { cursor, after, .. }) = observation {
            // Publishing the candidate also consumes the finding. A rejected
            // or interrupted candidate leaves the live cursor unchanged.
            crate::engine::writers::by(&memory, &writer)?
                .put(&cursor, &after)
                .await?;
            cancellation.check()?;
        }
        Ok(true)
    }
}
