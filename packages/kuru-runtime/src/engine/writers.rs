//! A generation follows a checked view. No mutable process or connection
//! state is consulted by workers that finish after their caller returns.

use super::*;
use kuru_memory::WriteProvenance;

#[cfg(test)]
mod tests;

pub(super) fn digest(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn generation(memory: &MemoryStore) -> Result<WriteProvenance> {
    memory
        .provenance()
        .cloned()
        .context("missing mode generation")
}

pub(crate) fn by(memory: &MemoryStore, writer: &kuru_memory::Writer) -> Result<MemoryStore> {
    let mut writes = generation(memory)?;
    writes.writer = writer.clone();
    Ok(memory.with_provenance(writes))
}

pub(crate) fn selected(
    memory: &MemoryStore,
    project: String,
    profile: &ModeProfile,
    session: Option<&str>,
) -> MemoryStore {
    let mut writes =
        WriteProvenance::runtime(crate::mode_version(profile), session.map(str::to_owned));
    writes.project = Some(project);
    memory.with_provenance(writes)
}

pub(super) fn note_edit(
    memory: &MemoryStore,
    project: String,
    profile: &ModeProfile,
) -> MemoryStore {
    // A standalone command has a checked project but no selected session.
    if memory.provenance().is_some_and(|writes| {
        writes.version.mode == profile.mode && writes.project.as_ref() == Some(&project)
    }) {
        memory.clone()
    } else {
        selected(memory, project, profile, None)
    }
}

impl Harness {
    /// A generated public answer keeps the writer of the last nonempty
    /// response, while its journal, session and edge updates are runtime work.
    pub(super) fn transcript_writer(
        &self,
        speaker: Option<kuru_memory::Writer>,
        updates: &[(String, Value)],
    ) -> Result<MemoryStore> {
        let Some(speaker) = speaker else {
            return Ok(self.memory.clone());
        };
        let mut writes = generation(&self.memory)?;
        writes.writer = speaker;
        for (key, _) in updates {
            writes.attribute_state(key, kuru_memory::Writer::Runtime);
        }
        Ok(self.memory.with_provenance(writes))
    }

    pub(super) fn tool_writer(&self, id: &str) -> Result<kuru_memory::Writer> {
        // A relationship may have changed focus since this proposal. Direct
        // dispatch outside a batch uses the current checked identity.
        if let Some(writer) = self.tool_batches.writer(id)? {
            Ok(writer)
        } else {
            Ok(self.instruction_parts(None, id, "", ActorPhase::Speak)?.2)
        }
    }

    /// A catalog action may address a different session or mode. Keep the
    /// current view unchanged until selection has actually been published.
    pub(super) fn session_memory(&self, mode: Mode, session: &str) -> Result<MemoryStore> {
        let mut writes = generation(&self.memory)?;
        if writes.version.mode != mode {
            writes.version = crate::mode_version(&self.profile_for(mode)?);
        }
        writes.session_id = Some(session.to_owned());
        writes.turn_id = None;
        Ok(self.memory.with_provenance(writes))
    }

    pub(super) fn writing_turn(&mut self, id: &str) -> Result<Turn<'_>> {
        let mut writes = generation(&self.memory)?;
        writes.turn_id = Some(id.to_owned());
        self.memory = self.memory.with_provenance(writes);
        Ok(Turn(self))
    }
}

/// An abandoned future must not leave the following operation in this turn.
/// Remove only the turn: recovery may have replaced the checked connection.
pub(super) struct Turn<'a>(pub(super) &'a mut Harness);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        if let Some(mut writes) = self.0.memory.provenance().cloned() {
            writes.turn_id = None;
            self.0.memory = self.0.memory.with_provenance(writes);
        }
    }
}
