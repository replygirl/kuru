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

/// Human-only note access for a document. Keep the retained owner roster and
/// disclosure rules pinned to the transcript cut, and fetch one exact note at
/// a time without holding any mutable view or paging through private history.
pub struct ShareableNotes {
    memory: MemoryStore,
    scope: String,
    revision: String,
    profile: ModeProfile,
    session: Session,
    roster: Topology,
    stages: kuru_core::development::Stages,
}

impl ShareableNotes {
    /// Public names at the selected revision. A transcript without notes does
    /// not need to load any current mode or activate its workspace authority.
    pub async fn names(
        memory: &MemoryStore,
        cut: &kuru_memory::StateReadCut,
        catalog: &SessionCatalogRecord,
        reader: Option<&Self>,
    ) -> Result<BTreeMap<String, String>> {
        let members;
        let (parts, relationships) = if let Some(reader) = reader {
            (&reader.roster.parts, &reader.roster.relationships)
        } else {
            let scope = memory.history_scope(&cut.provenance().project_scope)?;
            let keys = StateKeys::for_mode(scope, catalog.mode);
            let Some(row) = cut.get_versioned(&keys.membership).await? else {
                return Ok(BTreeMap::new());
            };
            members = MembershipRecord::decode(row.value, false)?;
            (&members.parts, &members.relationships)
        };
        let mut names = BTreeMap::new();
        for (id, name) in parts
            .iter()
            .map(|p| (&p.id, p.name.clone()))
            .chain(relationships.iter().map(|r| (&r.id, r.kind.to_string())))
        {
            ensure!(
                names.insert(id.clone(), name).is_none(),
                "ambiguous retained identity"
            );
        }
        Ok(names)
    }

    pub async fn at(
        memory: &MemoryStore,
        cut: &kuru_memory::StateReadCut,
        catalog: &SessionCatalogRecord,
        config: &Config,
        project: &Project,
    ) -> Result<Box<Self>> {
        let source = cut.provenance();
        ensure!(
            source.branch == "main"
                && memory.selected_view_name() == "main"
                && cut
                    .session_catalog_record(&catalog.session_id)
                    .await?
                    .as_ref()
                    == Some(catalog),
            "selected session does not match the committed project"
        );
        ensure!(
            !matches!(catalog.mode, Mode::Authored(_))
                || memory.session_in_workspace(project, catalog)?,
            "select notes from an authored mode in the session's original workspace"
        );
        let scope = memory.history_scope(&source.project_scope)?;
        let mut profile = config.mode_profile(catalog.mode)?;
        let keys = checked_state_keys(scope, &profile)?;
        let roster = topology_state::retained_at(cut, &keys, &profile).await?;
        if profile.has_existing_members() {
            bind_retained(&mut profile, &roster)?;
        }
        let session = match cut
            .get_versioned(&format!("{scope}/session/{}", catalog.session_id))
            .await?
        {
            Some(row) => serde_json::from_value(row.value).context("invalid retained session")?,
            None => session_from_cut(cut, catalog.clone()).await?,
        };
        ensure!(
            session.id == catalog.session_id && session.mode == profile.mode,
            "retained session and mode differ"
        );
        let mut stages = Default::default();
        if !profile.memory.development().is_empty()
            && let Some(row) = cut
                .get_versioned(&crate::development::key(scope, profile.mode))
                .await?
        {
            let record: crate::development::Record = serde_json::from_value(row.value)?;
            record.check(scope, &profile)?;
            stages = record.stages;
        }
        Ok(Box::new(Self {
            memory: memory.clone(),
            scope: scope.into(),
            revision: source.revision.clone(),
            profile,
            session,
            roster,
            stages,
        }))
    }

    /// Only a stable retained ID may identify the author of a shared note.
    pub async fn read(&self, owner: &str, sequence: i64) -> Result<(bool, String)> {
        let relationship = self
            .roster
            .relationships
            .iter()
            .any(|link| link.id == owner);
        ensure!(
            relationship || self.roster.parts.iter().any(|part| part.id == owner),
            "select a retained part or relationship ID"
        );
        let request = kuru_core::visibility::Request {
            scope: &self.scope,
            session: &self.session.id,
            actor: owner,
            view: "main",
            completed_turns: self.session.turns,
            phase: ActorPhase::Speak,
        };
        let grant =
            self.profile
                .grant_current(request, &self.stages, None, Some(&self.roster.parts))?;
        let text = self
            .memory
            .shareable_note(&grant, sequence, &self.revision)
            .await?
            .context("selected note is absent or unavailable for sharing")?;
        Ok((relationship, text))
    }
}
