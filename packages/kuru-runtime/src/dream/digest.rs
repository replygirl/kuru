//! At most one extra, tool-free completion per admitted dream participant.
//! The selection and the answer remain on that participant's candidate.
use super::*;
use crate::prompts;
use kuru_memory::ActorMemory;

pub(super) enum Digested {
    Recorded,
    Unneeded,
    /// No usable answer came back, and nothing was written.
    Unavailable(anyhow::Error),
}

impl Harness {
    pub(super) async fn digest_notes(
        &mut self,
        actor: &ActorMemory,
        candidate: &Candidate,
        topology: &Topology,
        cancellation: &CancellationToken,
    ) -> Result<Digested> {
        if self.is_agent_conversation() || self.session.id.starts_with("mcp-") {
            return Ok(Digested::Unneeded);
        }
        cancellation.check()?;
        let id = actor.grant().request().actor;
        let memory = candidate.view();
        let observation = cancellation
            .wait(self.digest_observation(&memory, id))
            .await?;
        let active = if actor.grant().personal_notes() {
            let Some(active) = self.personal_for(actor.grant(), topology) else {
                return Ok(Digested::Unneeded);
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
        let finding = observation.as_ref().map(|cue| cue.code.as_str());
        let mut draft = cancellation
            .wait(actor.prepare_digest(finding, active.as_ref().map(|a| (&a.access, branch))))
            .await?;
        if draft.is_some()
            && branch.is_none()
            && let Some(active) = &active
        {
            // Another project can change personal memory while the provider
            // answers. Select from this dream's own branch, which stays put.
            let branch = self.companion_for(active, candidate).await?;
            draft = cancellation
                .wait(actor.prepare_digest(finding, Some((&active.access, Some(&*branch)))))
                .await?;
        }
        let Some(draft) = draft else {
            return Ok(Digested::Unneeded);
        };
        let records = serde_json::to_string(draft.records())?;
        let input = user(&prompts::digest_request(&records));
        let reply = Box::pin(self.ask_for_digest(&memory, topology, id, input, cancellation)).await;
        let (answer, writer) = match reply {
            Ok(reply) => reply,
            Err(error) if stops_dream(&error) => return Err(error),
            Err(error) => return Ok(Digested::Unavailable(error)),
        };
        cancellation.check()?;
        if answer.trim().is_empty() {
            return Ok(Digested::Unneeded);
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
        Ok(Digested::Recorded)
    }
}
