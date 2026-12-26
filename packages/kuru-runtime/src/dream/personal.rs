//! A personal summary can only join the project candidate whose actor
//! produced it. The project review log keeps the proof, never the text.
use super::*;
use crate::personal::Active;
use kuru_memory::{ActorMemory, PersonalCandidate, PersonalDream};
use std::{convert::Infallible, sync::Arc};

pub(crate) enum Companion {
    Writing(PersonalCandidate),
    Sealed(PersonalDream),
    Rejected(Option<PersonalDream>),
}

impl Harness {
    pub(super) async fn companion_for(
        &mut self,
        active: &Active,
        candidate: &Candidate,
    ) -> Result<&mut PersonalCandidate> {
        if self.companion.is_none() {
            let branch = active.access.begin_dream(candidate).await?;
            self.companion = Some(Box::new(Companion::Writing(branch)));
        }
        let Some(Companion::Writing(branch)) = self.companion.as_deref_mut() else {
            anyhow::bail!("personal dream already sealed")
        };
        Ok(branch)
    }

    pub(super) async fn dream_summary(
        &mut self,
        actor: &ActorMemory,
        candidate: &Candidate,
        topology: &Topology,
        summary: &str,
    ) -> Result<bool> {
        if !actor.grant().personal_notes() {
            return Ok(actor
                .record_reflection(&self.operation_id, summary)
                .await?
                .is_some());
        }
        // A disabled or withheld actor has no alternate project destination.
        let Some(active) = self.personal_for(actor.grant(), topology) else {
            return Ok(false);
        };
        active.check_recipient(self.provider.as_ref()).await?;
        let Some(reflection) = actor.record_reflection(&self.operation_id, summary).await? else {
            return Ok(false);
        };
        let branch = self.companion_for(&active, candidate).await?;
        actor
            .consolidate_personal(&active.access, branch, reflection)
            .await?;
        Ok(true)
    }

    async fn authorized_companion(&mut self) -> Result<Arc<Active>> {
        if self.active_personal().is_none() {
            self.prepare_personal(&crate::CancellationToken::new())
                .await?;
        }
        let active = self
            .active_personal()
            .context("the original personal memory must be enabled for this dream")?;
        active.check_recipient(self.provider.as_ref()).await?;
        Ok(active)
    }

    pub(super) async fn seal_companion(
        &mut self,
        project: &Candidate,
    ) -> Result<Option<PersonalDream>> {
        if self.companion.is_none() {
            return Ok(None);
        }
        if let Some(Companion::Writing(branch)) = self.companion.as_deref_mut()
            && branch.is_empty().await?
        {
            // A digest that never arrived leaves nothing to publish here.
            branch.abandon().await?;
            self.companion = None;
            return Ok(None);
        }
        let active = self.authorized_companion().await?;
        let Some(Companion::Writing(branch)) = self.companion.as_deref_mut() else {
            anyhow::bail!("personal dream already sealed")
        };
        let proof = branch.seal(&active.access, project).await?;
        self.companion = Some(Box::new(Companion::Sealed(proof.clone())));
        Ok(Some(proof))
    }

    pub(super) async fn review_companion(
        &mut self,
        proof: Option<PersonalDream>,
        accept: bool,
    ) -> Result<()> {
        if let Some(Companion::Rejected(previous)) = self.companion.as_deref() {
            // A stopped rejection can finish the project step only. Never
            // turn it back into an approvable mixed dream.
            ensure!(
                !accept && *previous == proof,
                "personal dream already rejected"
            );
            return Ok(());
        }
        if let Some(pending) = self.companion.as_deref() {
            ensure!(
                matches!(pending, Companion::Sealed(checked) if Some(checked) == proof.as_ref()),
                "personal dream changed since inspection"
            );
        }
        if let Some(proof) = proof {
            if accept {
                self.authorized_companion().await?;
            }
            self.companion = Some(Box::new(Companion::Sealed(proof)));
        }
        Ok(())
    }

    pub(super) async fn promote_dream(
        &mut self,
        project: &Candidate,
        target: &str,
        cancellation: &CancellationToken,
    ) -> Result<String> {
        if self.companion.is_none() {
            return project.promote_exact(target).await;
        }
        let active = self.authorized_companion().await?;
        let Some(Companion::Sealed(proof)) = self.companion.as_deref() else {
            anyhow::bail!("personal dream is not ready for publication")
        };
        let provider = self.provider.clone();
        let cancelled = async {
            let stopped = cancellation.wait(std::future::pending::<Result<Infallible>>());
            match stopped.await {
                Err(error) => error,
                Ok(never) => match never {},
            }
        };
        proof
            .publish(&active.access, project, target, cancelled, async {
                active.check_recipient(provider.as_ref()).await?;
                cancellation.check()
            })
            .await
    }

    pub(crate) async fn reject_companion(&mut self, project: &Candidate) -> Result<()> {
        let rejected = match self.companion.as_deref_mut() {
            None | Some(Companion::Rejected(_)) => return Ok(()),
            Some(Companion::Writing(branch)) => {
                branch.abandon().await?;
                None
            }
            Some(Companion::Sealed(proof)) => {
                let proof = proof.clone();
                self.reject_personal_dream(&proof, project).await?;
                Some(proof)
            }
        };
        // An interrupted project abandonment can never fall back to
        // project-only promotion once the companion has been rejected.
        self.companion = Some(Box::new(Companion::Rejected(rejected)));
        Ok(())
    }
}
