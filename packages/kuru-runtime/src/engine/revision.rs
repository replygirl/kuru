//! Project one checked historical operation for the person inspecting it.
//! In particular, never forward membership, peer offers or current wording.
use super::*;
use kuru_memory::{
    HistoryOwner, HistoryRefusal, RevisionComparison, RevisionRecord, RevisionTarget,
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
}

pub async fn inspect_revision(memory: &MemoryStore, hash: &str) -> Result<RevisionDetail> {
    project(memory.revision_record(hash, true).await?)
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
    let filter = owner.map(|identity| HistoryOwner {
        mode,
        identity: identity.to_owned(),
    });
    memory
        .compare_revisions(select(from)?, select(to)?, filter, limit)
        .await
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
            } => (true, id, instruction_sha256),
            Writer::Relationship {
                id,
                instruction_sha256,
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
