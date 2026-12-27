//! Personal corrections run against the selected live layout. No actor grant,
//! prompt, permission request or provider is involved.

use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditNoteResult {
    pub mode: Mode,
    pub identity: String,
    pub sequence: i64,
    pub history_retained: bool,
    pub receipt: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteEditHistory {
    pub mode: Mode,
    pub identity: String,
    pub sequence: i64,
    #[serde(flatten)]
    pub edits: kuru_memory::NoteEdits,
}

/// Each page resolves the same logical owner at the first page's revision.
pub async fn read_notes_page(
    memory: &MemoryStore,
    cwd: &Path,
    mode: impl OfflineMode,
    identity: &str,
    cursor: Option<kuru_memory::MessageCursor>,
    limit: usize,
) -> Result<(
    NotesView,
    kuru_memory::MessageSnapshot,
    Option<kuru_memory::MessageCursor>,
)> {
    use kuru_memory::{
        MessageDirection, MessageNamespace, MessageScope, MessageStart, MessageStream,
    };
    ensure!(
        (1..=1000).contains(&limit),
        "notes limit must be between 1 and 1000"
    );
    let profile = mode.offline_profile()?;
    let mode = profile.mode;
    let (identity, project, storage) = retained_identity(memory, cwd, &profile, identity).await?;
    let scope = MessageScope {
        namespace: MessageNamespace {
            history_scope: memory.history_scope(&project)?.into(),
            stream: MessageStream::Notes {
                mode: storage,
                owner: identity.clone(),
            },
        },
        session_id: None,
    };
    let start = match cursor {
        Some(cursor) => MessageStart::Continue { cursor },
        None => MessageStart::From {
            id: None,
            revision: None,
        },
    };
    let page = memory
        .message_page(&scope, MessageDirection::Older, start, limit)
        .await?;
    let notes = page
        .rows
        .into_iter()
        .rev()
        .map(|row| -> Result<StoredNote> {
            let content = row
                .message
                .plain_text()
                .context("stored note contains structured content")?
                .to_owned();
            Ok(StoredNote {
                sequence: row.id.sequence,
                role: row.message.role,
                content,
                origin: row.origin,
                derived: row.derived,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok((
        NotesView {
            mode,
            identity,
            notes,
            requested_limit: limit,
            truncated: page.next.is_some(),
        },
        page.snapshot,
        page.next,
    ))
}

pub async fn read_note_edits(
    memory: &MemoryStore,
    cwd: &Path,
    mode: impl OfflineMode,
    identity: &str,
    sequence: i64,
    limit: usize,
) -> Result<NoteEditHistory> {
    let profile = mode.offline_profile()?;
    let mode = profile.mode;
    let (identity, namespace, _) =
        resolve_notes_namespace_with_profile(memory, cwd, &profile, identity).await?;
    let edits = memory.note_edits(&namespace, sequence, limit).await?;
    Ok(NoteEditHistory {
        mode,
        identity,
        sequence,
        edits,
    })
}

pub async fn edit_note(
    memory: &MemoryStore,
    cwd: &Path,
    mode: impl OfflineMode,
    identity: &str,
    sequence: i64,
    text: &str,
) -> Result<EditNoteResult> {
    edit_selected(
        memory,
        cwd,
        &mode.offline_profile()?,
        identity,
        sequence,
        None,
        text,
    )
    .await
}

async fn edit_selected(
    memory: &MemoryStore,
    cwd: &Path,
    profile: &ModeProfile,
    identity: &str,
    sequence: i64,
    previous: Option<&str>,
    text: &str,
) -> Result<EditNoteResult> {
    let (identity, namespace, project) =
        resolve_notes_namespace_with_profile(memory, cwd, profile, identity).await?;
    writers::note_edit(memory, project, profile)
        .edit_note(&namespace, sequence, previous, text)
        .await?;
    let mode = profile.mode;
    let receipt = format!(
        "Edited {mode} {identity} note #{sequence}. Original wording retained in history. \
         Summaries, other dream notes and conversations are unchanged and may still reflect it."
    );
    Ok(EditNoteResult {
        mode,
        identity,
        sequence,
        history_retained: true,
        receipt,
    })
}

impl Harness {
    pub async fn edit_displayed_note(
        &mut self,
        mode: Mode,
        identity: &str,
        note: &StoredNote,
        replacement: &str,
    ) -> Result<EditNoteResult> {
        ensure!(
            mode == self.profile.mode,
            "notes view belongs to another mode"
        );
        edit_selected(
            &self.memory,
            &self.cwd,
            &self.profile,
            identity,
            note.sequence,
            Some(&note.content),
            replacement,
        )
        .await
    }

    pub async fn forget_displayed_note(
        &mut self,
        mode: Mode,
        identity: &str,
        sequence: i64,
    ) -> Result<ForgetNoteResult> {
        ensure!(
            mode == self.profile.mode,
            "notes view belongs to another mode"
        );
        forget_note_with_profile(&self.memory, &self.cwd, &self.profile, identity, sequence).await
    }
}
