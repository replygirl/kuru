//! Only an explicit decision can leave the read-only review boundary.
//! Use the ordinary publisher, checked abandonment and compensating undo.
use super::*;
use kuru_core::development::Observations;
use serde_json::Value;

#[derive(Clone, Debug)]
pub enum DreamDecision {
    Accept(CandidateReview),
    Reject(CandidateReview),
    Undo(DreamReview),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DreamOutcome {
    Accepted,
    Rejected,
    Undone,
    Refused,
    StalePosition,
    Conflict,
    Unresolved,
}

#[derive(Debug)]
struct StalePosition;
impl std::fmt::Display for StalePosition {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("public position replies are outside the current window")
    }
}
impl std::error::Error for StalePosition {}

struct ReviewEvidence<'a> {
    proof: &'a Completion,
    report: &'a DreamReport,
    rejection: Option<&'a CandidateRefStatus>,
}

impl Harness {
    pub fn review_pending(&self) -> bool {
        self.pending_review.is_some()
    }

    /// Record the operation actually proved at the publication or abandonment
    /// boundary. Missing refs and requested actions cannot establish success.
    pub(crate) fn prove_review(&mut self, outcome: DreamOutcome) {
        if self.pending_review == Some(DreamOutcome::Unresolved) {
            self.pending_review = Some(outcome);
        }
    }

    pub async fn decide_dream(
        &mut self,
        decision: DreamDecision,
        cancellation: &CancellationToken,
    ) -> Result<DreamOutcome> {
        ensure!(
            !self.review_pending(),
            "a previous dream decision needs its outcome checked"
        );
        let _work = self.driver_work(cancellation)?;
        cancellation.check()?;
        if self.pending_candidate.is_some() {
            ensure!(
                self.pending_candidate_resolution == PendingCandidateResolution::Explicit,
                "resolve the pending candidate operation first"
            );
            ensure!(
                !matches!(decision, DreamDecision::Undo(_)),
                "resolve the open candidate first"
            );
            self.memory.reconcile().await?;
        } else {
            self.reconcile().await?;
        }
        let _lease = cancellation.wait(self.memory.acquire_dream_lease()).await?;
        cancellation.check()?;
        let result = match &decision {
            DreamDecision::Undo(selected) => {
                Box::pin(self.undo_reviewed(selected, cancellation)).await
            }
            DreamDecision::Accept(selected) | DreamDecision::Reject(selected) => {
                Box::pin(self.resolve_reviewed(
                    selected,
                    matches!(decision, DreamDecision::Accept(_)),
                    cancellation,
                ))
                .await
            }
        };
        self.finish_review(result)
    }

    /// Resolve only the operation already admitted. Keep the mutation fence
    /// installed across every await, including a second lost reply.
    pub async fn settle_dream_decision(&mut self) -> Result<DreamOutcome> {
        ensure!(self.review_pending(), "no pending dream decision");
        let result = Box::pin(self.reconcile_storage(true)).await.map(|_| ());
        self.finish_review(result)
    }

    fn finish_review(&mut self, result: Result<()>) -> Result<DreamOutcome> {
        let Some(outcome) = self.pending_review else {
            // Validation/admission failed before any action was dispatched.
            if result.as_ref().is_err_and(|e| e.is::<StalePosition>()) {
                return Ok(DreamOutcome::StalePosition);
            }
            result?;
            return Ok(DreamOutcome::Refused);
        };
        if outcome != DreamOutcome::Unresolved {
            self.pending_review = None;
            return Ok(outcome);
        }
        if result.as_ref().is_err_and(|e| e.is::<CandidateConflict>())
            && self.pending_candidate_resolution == PendingCandidateResolution::Explicit
        {
            self.pending_review = None;
            return Ok(DreamOutcome::Conflict);
        }
        if self.pending_publication.is_none()
            || (self.pending_candidate_resolution == PendingCandidateResolution::Explicit
                && matches!(
                    self.pending_publication.as_ref().map(|p| &p.proof),
                    Some(PublicationProof::CandidatePromotion {
                        status: CandidatePromotionStatus::OpenUnchanged
                            | CandidatePromotionStatus::OpenConflict,
                        ..
                    })
                ))
        {
            self.pending_review = None;
            return Ok(DreamOutcome::Refused);
        }
        Ok(DreamOutcome::Unresolved)
    }

    async fn undo_reviewed(
        &mut self,
        selected: &DreamReview,
        cancellation: &CancellationToken,
    ) -> Result<()> {
        let expected = selected
            .id
            .filter(|_| selected.undo_available)
            .context("this dream has no current undo")?;
        let mut undo = prepare_undo_dream(
            &self.config,
            &self.scope,
            &self.memory,
            Some(&self.session.id),
            Some(&self.profile),
        )
        .await?;
        ensure!(
            undo.dream_id == Some(expected),
            "another dream replaced this undo"
        );
        let row = self
            .memory
            .lookup_message(
                &MessageScope {
                    namespace: self.dream_namespace(),
                    session_id: None,
                },
                &selected.message,
                None,
            )
            .await?
            .row
            .context("reviewed live dream is missing")?;
        let entry = Entry::parse(&row, self.config.mode).context("reviewed live dream changed")?;
        ensure!(
            entry.project(row.id, Some(expected)) == *selected,
            "reviewed undo selection changed"
        );
        // Existing recovery can check live values when a local call was dropped
        // after commit. Bind that check to this exact compensation request.
        undo.updates.push((
            format!("{}/{}/reviewed-undo", self.scope, self.config.mode),
            json!({"dream":expected, "request":Uuid::new_v4()}),
        ));
        cancellation.check()?;
        self.pending_review = Some(DreamOutcome::Unresolved);
        self.persist_membership(undo.topology, undo.expectation, undo.updates, false, None)
            .await
    }

    async fn resolve_reviewed(
        &mut self,
        selected: &CandidateReview,
        accept: bool,
        cancellation: &CancellationToken,
    ) -> Result<()> {
        let expected = selected
            .proposed
            .as_ref()
            .context("no complete dream was reviewed")?;
        let (message, entry) = self
            .completed_dream(&selected.status)
            .await?
            .context("dream has no proved completion")?;
        ensure!(
            entry.project(message, None) == *expected,
            "reviewed proposal changed"
        );
        let proof = entry
            .completion
            .context("dream lacks completion evidence")?;
        let (Some(base), Some(head)) = (&selected.status.base, &selected.status.head) else {
            anyhow::bail!("dream candidate is not open")
        };
        let candidate = if let Some(candidate) = &self.pending_candidate {
            ensure!(
                candidate.branch() == selected.status.branch && candidate.base() == base,
                "another candidate is pending"
            );
            candidate.clone()
        } else {
            self.memory
                .reattach_dream(
                    proof.creation,
                    proof.generation.as_deref(),
                    &selected.status,
                )
                .await?
        };
        let memory = candidate.view();
        let review = ReviewEvidence {
            proof: &proof,
            report: &entry.report,
            rejection: (!accept).then_some(&selected.status),
        };
        let topology = self
            .validate_staged_dream(&memory, &review, cancellation)
            .await?;
        let actor_namespaces = prepared_actor_namespaces(&self.scope, &self.profile, &topology)?;
        ensure!(
            memory.revision().await? == *head
                && self.memory.candidate_ref_status(candidate.branch()).await? == selected.status,
            "dream changed during validation"
        );
        cancellation.check()?;
        Box::pin(self.review_companion(proof.personal, accept)).await?;
        self.pending_publication = Some(PendingPublication {
            config: self.config.clone(),
            profile: self.profile.clone(),
            actor_namespaces,
            topology,
            session: self.session.clone(),
            updates: vec![],
            proof: PublicationProof::CandidatePromotion {
                base: base.clone(),
                target: head.clone(),
                report: entry.report,
                status: match selected.status.state {
                    CandidateRefState::OpenUnchanged => CandidatePromotionStatus::OpenUnchanged,
                    CandidateRefState::OpenConflict => CandidatePromotionStatus::OpenConflict,
                    _ => anyhow::bail!("candidate is not proved open"),
                },
                reconciliation_attempts: 0,
            },
            scope: PublicationScope::Membership { session: false },
        });
        self.pending_candidate = Some(candidate);
        self.pending_candidate_resolution = PendingCandidateResolution::Explicit;
        self.pending_review = Some(DreamOutcome::Unresolved);
        if !accept {
            return self.abandon_pending_dream_checked(Some(head)).await;
        }
        self.drive_dream_promotion(true, cancellation).await?;
        self.publish_pending_dream().await
    }

    async fn validate_staged_dream(
        &self,
        memory: &MemoryStore,
        review: &ReviewEvidence<'_>,
        cancellation: &CancellationToken,
    ) -> Result<Topology> {
        let proof = review.proof;
        let report = review.report;
        let keys = checked_state_keys(&self.scope, &self.profile)?;
        let snapshot = topology_state::load(memory, &keys, &self.profile, None, None).await?;
        let staged = snapshot.topology;
        validate_topology_with_profile(&staged, &self.config, &self.profile)?;
        let last = memory
            .get(&format!("{}/{}/last-dream", self.scope, self.config.mode))
            .await?
            .context("dream completion record missing")?;
        ensure!(
            last["id"] == json!(proof.id) && last["base"] == proof.base,
            "dream completion changed"
        );
        let mut prior = staged.clone();
        let mut before = None;
        let mut promoted = None;
        let membership_changed = !report.accepted.is_empty() || changed_membership(&proof.stages);
        if membership_changed || !proof.stages.is_empty() || !proof.adjustments.is_empty() {
            let undo = memory
                .get(&keys.dream_undo)
                .await?
                .context("dream undo record missing")?;
            ensure!(
                undo["dream_id"] == json!(proof.id),
                "dream undo record changed"
            );
            promoted = undo
                .get("promoted")
                .cloned()
                .map(serde_json::from_value::<crate::dream::Promoted>)
                .transpose()?;
            let members = if undo.get("previous").is_some() {
                let undo: development::Undo = serde_json::from_value(undo)?;
                undo.previous.check(&self.scope, &self.profile)?;
                before = Some((undo.previous, undo.consumption));
                undo.membership
            } else {
                Some(MembershipRecord::decode(undo, false)?)
            };
            ensure!(
                members.is_some() == membership_changed,
                "membership differs from report"
            );
            if let Some(members) = members {
                ensure!(
                    members.record_format == topology_state::MEMBERSHIP_FORMAT,
                    "unsupported membership format"
                );
                prior.parts = members.parts;
                prior.changes = members.changes;
                prior.relationships = members.relationships;
                validate_topology_with_profile(&prior, &self.config, &self.profile)?;
            }
        }
        let (mut expected, checked) = self.plan_dream(&prior, report.accepted.clone())?;
        ensure!(
            checked.rejected.is_empty(),
            "a reviewed proposal is no longer valid"
        );
        // Generic additions draw random UUIDs. A public position is instead
        // derived from its verified origin and must keep that exact ID.
        for (added, stored) in expected
            .parts
            .iter_mut()
            .zip(&staged.parts)
            .skip(prior.parts.len())
        {
            Uuid::parse_str(&stored.id)?;
            if self.profile.units.roster.public_origin.is_some() {
                ensure!(added.id == stored.id, "public position identity changed");
            } else {
                added.id.clone_from(&stored.id);
            }
        }
        let fresh = self.profile.units.roster.public_origin.is_none()
            || Box::pin(self.recheck_origins(
                memory,
                &prior,
                &mut expected,
                (proof, report),
                review.rejection.is_none(),
                cancellation,
            ))
            .await?;
        Box::pin(self.validate_development(memory, &last, &prior, review, before, &mut expected))
            .await?;
        ensure!(
            expected.parts == staged.parts
                && expected.relationships == staged.relationships
                && expected.changes == staged.changes,
            "staged membership differs from the reviewed proposals or stage effects"
        );
        ensure!(
            promoted.is_none_or(|kept| kept == crate::dream::Promoted::between(&prior, &staged)),
            "dream undo record names other changes"
        );
        ensure!(fresh, StalePosition);
        Ok(staged)
    }

    async fn validate_development(
        &self,
        memory: &MemoryStore,
        last: &Value,
        prior: &Topology,
        review: &ReviewEvidence<'_>,
        before: Option<(development::Record, Option<development::Consumption>)>,
        expected: &mut Topology,
    ) -> Result<()> {
        let proof = review.proof;
        let declared = !self.profile.memory.development().is_empty()
            || !self.profile.memory.experience().is_empty();
        let Some(evidence) = last.get("development") else {
            ensure!(
                !declared
                    && proof.stages.is_empty()
                    && proof.adjustments.is_empty()
                    && !review
                        .report
                        .rejected
                        .iter()
                        .any(|r| refused_track(r).is_some())
                    && before.is_none(),
                "development evidence missing"
            );
            return Ok(());
        };
        ensure!(
            declared
                && evidence["scope"] == self.scope
                && evidence["mode"] == json!(self.config.mode)
                && evidence["session"] == proof.session,
            "development evidence changed scope"
        );
        let observations: Observations = serde_json::from_value(evidence["observations"].clone())?;
        let staged = self.development_record(memory).await?;
        let used: Option<development::Consumption> =
            serde_json::from_value(evidence["consumption"].clone())?;
        let (original, cursor) = self
            .reviewed_development(&proof.session, review.rejection)
            .await?;
        let checked = self
            .capture_fresh(memory, prior, &proof.session, Some(cursor))
            .await?
            .map(|(record, _)| record);
        ensure!(
            used == checked,
            "staged observations no longer match their versions"
        );
        let initial = match &before {
            Some((previous, recorded)) => {
                ensure!(&used == recorded, "undo observations disagree");
                previous
            }
            None => {
                ensure!(
                    proof.stages.is_empty() && proof.adjustments.is_empty(),
                    "missing previous development"
                );
                &staged
            }
        };
        // Only another dream may update this record. Even a report
        // claiming no changes cannot supply its own earlier values.
        ensure!(
            initial == &original,
            "development changed since this dream started"
        );
        let active = prior
            .parts
            .iter()
            .filter(|p| p.active && self.profile.units.voiced(&p.id))
            .map(|p| p.id.clone())
            .collect::<Vec<_>>();
        let (mut after, plan, adjustments) = initial.advance(
            &self.profile,
            observations,
            used.as_ref(),
            self.profile.consolidation_plan(&active),
        )?;
        kuru_core::validate_consolidation_plan(&plan, &active.into_iter().collect())?;
        let (mut stages, refused) =
            self.apply_stages(expected, proof.id, &initial.stages, &mut after.stages)?;
        ensure!(
            review
                .report
                .rejected
                .iter()
                .filter(|r| refused_track(r).is_some())
                .eq(&refused),
            "reviewed stage refusals changed"
        );
        if evidence.get("format").is_none() {
            // Earlier reports carried stage indices in name order. They
            // never authorize the later roster or experience extensions.
            ensure!(
                self.profile.memory.experience().is_empty()
                    && self.fresh_findings().next().is_none()
                    && refused.is_empty()
                    && !changed_membership(&stages),
                "earlier evidence cannot authorize stage effects"
            );
            stages.sort_by(|a, b| a.track.cmp(&b.track));
            for stage in &mut stages {
                stage.details = None;
            }
        } else {
            ensure!(
                evidence["format"] == 2,
                "unsupported developmental evidence"
            );
        }
        ensure!(
            staged == after && stages == proof.stages && adjustments == proof.adjustments,
            "reviewed developmental changes no longer validate"
        );
        Ok(())
    }
}
