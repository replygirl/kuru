//! Project one checked historical operation for the person inspecting it.
//! In particular, never forward membership, peer offers or current wording.
use super::*;
use kuru_memory::{
    HistoryOwner, HistoryRefusal, RecordKey, RecordOrigin, RevertChoices, RevertDecision,
    RevertOutcome, RevertPreview, RevisionComparison, RevisionRecord, RevisionTarget,
    WriteProvenance, Writer,
};

#[derive(Debug, Serialize)]
pub struct RevisionDetail {
    #[serde(flatten)]
    pub revision: Revision,
    pub operation_id: Option<String>,
    pub writes: Option<WriteProvenance>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub instructions: Vec<InstructionEvidence>,
}

#[derive(Debug, Serialize)]
pub struct InstructionEvidence {
    #[serde(flatten)]
    pub writer: Writer,
    #[serde(flatten)]
    pub wording: InstructionWording,
}

#[derive(Debug, Serialize)]
#[serde(tag = "wording", rename_all = "snake_case")]
pub enum InstructionWording {
    Retained { instruction: String },
    Unavailable { reason: &'static str },
}

impl Harness {
    pub async fn memory_revision(&self, hash: &str) -> Result<RevisionDetail> {
        inspect_revision(&self.memory, hash).await
    }

    pub fn can_revert_notes(&self, owner: &HistoryOwner) -> bool {
        self.profile.storage_mode(&owner.identity) == owner.mode
            && self.profile.units.voiced(&owner.identity)
            && !self.profile.personal_notes(&owner.identity)
            && self
                .topology
                .parts
                .iter()
                .any(|part| part.id == owner.identity)
            && !self.active_turn.load(Ordering::Acquire)
            && !self.review_pending()
            && self.pending_selection.is_none()
            && self.pending_candidate.is_none()
            && self.pending_publication.is_none()
            && !self.driver.is_lost()
    }

    pub async fn preview_displayed_revert(
        &self,
        owner: &HistoryOwner,
        target: &str,
        displayed: &str,
    ) -> Result<RevertPreview> {
        ensure!(self.can_revert_notes(owner), HistoryRefusal::Ineligible);
        let preview = preview_revert(
            &self.memory,
            &self.cwd,
            &self.profile,
            &owner.identity,
            target,
        )
        .await?;
        ensure!(preview.current == displayed, HistoryRefusal::StalePreview);
        Ok(preview)
    }

    pub async fn confirm_displayed_revert(
        &mut self,
        preview: &RevertPreview,
        choices: RevertChoices,
    ) -> Result<RevertReceipt> {
        ensure!(
            self.can_revert_notes(&preview.owner),
            HistoryRefusal::Ineligible
        );
        apply_revert(
            &self.memory,
            &self.cwd,
            &self.profile,
            preview,
            &preview.confirmation,
            choices,
        )
        .await
    }
}

pub async fn inspect_revision(memory: &MemoryStore, hash: &str) -> Result<RevisionDetail> {
    project(memory.revision_record(hash, true).await?)
}

fn select(text: &str) -> Result<RevisionTarget> {
    let Some((branch, hashes)) = text.split_once('@') else {
        return Ok(RevisionTarget::main(text));
    };
    let (base, head) = hashes.split_once('@').ok_or(HistoryRefusal::Invalid)?;
    Ok(RevisionTarget::Candidate {
        branch: branch.to_owned(),
        base: base.to_owned(),
        head: head.to_owned(),
    })
}

/// The selected mode, with each stored part bound to the member that keeps
/// it. A command that names a part needs this to look where the part lives.
pub async fn stored_profile(
    memory: &MemoryStore,
    cwd: &Path,
    config: &Config,
) -> Result<ModeProfile> {
    let mut profile = config.mode_profile(config.mode)?;
    if profile.has_existing_members() {
        let project = project_scope(cwd)?;
        let keys = checked_state_keys(memory.history_scope(&project)?, &profile)?;
        let stored = topology_state::load(memory, &keys, &profile, None, None).await?;
        topology_state::bind(&mut profile, &stored.topology)?;
    }
    Ok(profile)
}

/// Resolve a historical identity exactly. A name or alias from today's pool
/// could refer to a different member at either endpoint.
pub async fn compare_revisions(
    memory: &MemoryStore,
    from: &str,
    to: &str,
    mode: Mode,
    owner: Option<&str>,
    limit: usize,
) -> Result<RevisionComparison> {
    let filter = owner.map(|identity| HistoryOwner {
        mode,
        identity: identity.to_owned(),
    });
    memory
        .compare_revisions(select(from)?, select(to)?, filter, limit)
        .await
}

pub async fn record_origin(
    memory: &MemoryStore,
    at: Option<&str>,
    mode: Mode,
    identity: &str,
    record: RecordKey,
) -> Result<RecordOrigin> {
    let at = match at {
        Some(target) => select(target)?,
        None => RevisionTarget::main(memory.revision().await?),
    };
    let owner = HistoryOwner {
        mode,
        identity: identity.to_owned(),
    };
    memory.record_origin(at, owner, record).await
}

#[derive(Debug, Serialize)]
pub struct RevertReceipt {
    pub owner: HistoryOwner,
    pub target: String,
    pub previous: String,
    pub revision: String,
    pub decisions: Vec<RevertDecision>,
    pub forget_receipts: Vec<ForgetNoteResult>,
    pub history_retained: bool,
}

// The operator selects an exact stored identity, never a mutable display
// alias. The owner independently checks membership and resolves both layouts.
fn check_owner(
    memory: &MemoryStore,
    cwd: &Path,
    profile: &ModeProfile,
    owner: &HistoryOwner,
) -> Result<String> {
    ensure!(
        profile.storage_mode(&owner.identity) == owner.mode
            && profile.units.voiced(&owner.identity)
            && !profile.personal_notes(&owner.identity),
        HistoryRefusal::Ineligible
    );
    let project = project_scope(cwd)?;
    profile.locations(memory.history_scope(&project)?, &owner.identity)?;
    Ok(project)
}

pub async fn preview_revert(
    memory: &MemoryStore,
    cwd: &Path,
    profile: &ModeProfile,
    identity: &str,
    target: &str,
) -> Result<RevertPreview> {
    let owner = HistoryOwner {
        mode: profile.storage_mode(identity),
        identity: identity.to_owned(),
    };
    check_owner(memory, cwd, profile, &owner)?;
    memory.preview_revert(owner, target.to_owned()).await
}

pub async fn apply_revert(
    memory: &MemoryStore,
    cwd: &Path,
    profile: &ModeProfile,
    preview: &RevertPreview,
    confirmation: &str,
    choices: RevertChoices,
) -> Result<RevertReceipt> {
    let request = preview.confirm(confirmation, choices)?;
    let project = check_owner(memory, cwd, profile, &request.owner)?;
    let operator = writers::note_edit(memory, project, profile);
    if let Err(error) = operator.apply_revert(&request).await
        && (error.is::<HistoryRefusal>() || operator.reconcile().await? != Some(true))
    {
        return Err(error);
    }
    let mut evidence = operator.revert_evidence(&request).await.context(
        "revert accepted but the revision could not be verified, inspect memory history",
    )?;
    let forget_receipts = request
        .decisions
        .iter()
        .filter(|row| row.outcome == RevertOutcome::Forgotten)
        .map(|row| {
            ForgetNoteResult::retained(
                request.owner.mode,
                request.owner.identity.clone(),
                row.sequence,
                evidence
                    .remaining_digests
                    .remove(&row.sequence)
                    .unwrap_or_default(),
            )
        })
        .collect();
    Ok(RevertReceipt {
        owner: request.owner,
        target: request.target,
        previous: request.current,
        revision: evidence.revision,
        decisions: request.decisions,
        forget_receipts,
        history_retained: true,
    })
}

fn project(record: RevisionRecord) -> Result<RevisionDetail> {
    let mut parts = BTreeMap::new();
    if let Some(value) = record.membership {
        let membership = MembershipRecord::decode(value, false)
            .map_err(|_| anyhow::anyhow!("invalid historical membership"))?;
        for part in membership.parts {
            parts
                .entry(part.id.clone())
                .and_modify(|value| *value = None)
                .or_insert(Some(part));
        }
    }
    let mut seen = BTreeSet::new();
    let mut instructions = Vec::new();
    for (_, writer) in record.writes.iter().flat_map(WriteProvenance::writers) {
        let (part, id, digest) = match writer {
            Writer::Runtime => continue,
            Writer::Part {
                id,
                instruction_sha256,
                ..
            } => (true, id, instruction_sha256),
            Writer::Relationship {
                id,
                instruction_sha256,
                ..
            } => (false, id, instruction_sha256),
        };
        if !seen.insert((part, id, digest)) {
            continue;
        }
        // A mode can vary the canonical inventory hint. Only reproduce
        // text that matches the digest of the instruction actually offered.
        let wording = parts
            .get(id)
            .and_then(Option::as_ref)
            .filter(|_| part)
            .and_then(|peer| {
                [true, false]
                    .into_iter()
                    .map(|reference| peer.offered_instruction(reference))
                    .find(|text| writers::digest(text) == *digest)
            })
            .map_or(
                InstructionWording::Unavailable {
                    reason: "wording was not kept at this revision",
                },
                |text| InstructionWording::Retained {
                    instruction: text.into_owned(),
                },
            );
        instructions.push(InstructionEvidence {
            writer: writer.clone(),
            wording,
        });
    }
    Ok(RevisionDetail {
        revision: record.revision,
        operation_id: record.operation_id,
        writes: record.writes,
        instructions,
    })
}

#[cfg(test)]
mod tests;
