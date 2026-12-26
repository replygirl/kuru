//! The active note remains a single ordinary message. The edit marker carries
//! provenance, never historical text. Its key follows the logical owner through
//! layout moves. Earlier wording comes only from the actual Dolt change.
use super::*;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "by", rename_all = "snake_case", deny_unknown_fields)]
pub enum Editor {
    Part {
        session: String,
        reference: String,
        selector: Option<Box<kuru_core::items::Selector>>,
    },
    Person {
        sequence: i64,
        expected: Option<String>,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RevisionRequest {
    pub scope: String,
    pub mode: Mode,
    pub actor: String,
    pub namespace: String,
    pub editor: Editor,
    pub text: String,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum NoteEditor {
    Person,
    Part,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct NoteEdit {
    pub revision: String,
    pub editor: NoteEditor,
    pub previous: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct NoteEdits {
    pub entries: Vec<NoteEdit>,
    pub truncated: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EditProof {
    editor: NoteEditor,
    reference: String,
    parent: String,
}

pub(in crate::store) fn edit_marker(
    key: String,
    sequence: i64,
    text: &str,
    editor: NoteEditor,
    parent: String,
) -> Result<(String, String)> {
    let proof = EditProof {
        editor,
        reference: note_reference(&key, sequence, text),
        parent,
    };
    Ok((key, serde_json::to_string(&proof)?))
}

pub(crate) fn note_reference(namespace: &str, sequence: i64, content: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(namespace.as_bytes());
    digest.update([0]);
    digest.update(sequence.to_be_bytes());
    digest.update(content.as_bytes());
    let digest = digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("{sequence}:{digest}")
}

pub(crate) fn correction_key(scope: &str, mode: Mode, actor: &str, sequence: i64) -> String {
    let owner = format!("{scope}/{mode}/{actor}");
    format!("note-edit/{}", note_reference(&owner, sequence, ""))
}

pub(crate) fn corrected(
    key: &str,
    value: Option<Value>,
    sequence: i64,
    content: &str,
) -> Result<bool> {
    let Some(value) = value else { return Ok(false) };
    let proof: EditProof = serde_json::from_value(value)?;
    Ok(proof.editor == NoteEditor::Person
        && proof.reference == note_reference(key, sequence, content))
}

impl Editor {
    fn sequence(&self) -> Result<i64> {
        match self {
            Self::Part { reference, .. } => reference
                .split_once(':')
                .context("invalid note reference")?
                .0
                .parse()
                .context("invalid note sequence"),
            Self::Person { sequence, .. } => Ok(*sequence),
        }
    }
}

impl MemoryStore {
    pub(crate) async fn revise_note(&self, request: RevisionRequest) -> Result<()> {
        self.ensure_history_scope(&request.scope)?;
        ensure!(self.branch == "main", "note revision requires live memory");
        ensure!(
            !request.text.trim().is_empty() && request.text.len() <= 8192,
            "note must contain text and fit within 8192 bytes"
        );
        session_identity("note owner", &request.actor, 1024)?;
        let sequence = request.editor.sequence()?;
        let label = match &request.editor {
            Editor::Part {
                session, reference, ..
            } => {
                session_identity("note revision session", session, 128)?;
                identifier("note reference", reference, 96)?;
                format!("revise private note by part {} #{sequence}", request.actor)
            }
            Editor::Person { .. } => format!("edit note #{sequence} by person"),
        };
        self.mutate(&label, Mutation::ReviseNote(request)).await
    }

    pub(crate) async fn note_edits(
        &self,
        namespace: &str,
        sequence: i64,
        limit: usize,
    ) -> Result<NoteEdits> {
        self.readable()?;
        ensure!(self.branch == "main", "note edits require live history");
        ensure!(
            (1..=100).contains(&limit),
            "edit history limit must be between 1 and 100"
        );
        let (scope, mode, actor) =
            private_owner(namespace).context("invalid private note location")?;
        self.ensure_history_scope(scope)?;
        let layout = PublishedLayout::decode(self.get(&PublishedLayout::key(scope, mode)).await?)?;
        ensure!(
            layout.layout.resolve(scope, mode, actor)?.notes == namespace,
            "not the active notes location"
        );
        let key = correction_key(scope, mode, actor, sequence);
        // The main log excludes unrelated refs. Matching both diffs on the
        // same parent ignores later layout-only moves and merge copies.
        crate::pool::within(QUERY_TIMEOUT, async {
            let mut query = sqlx::QueryBuilder::<MySql>::new(
                "SELECT d.to_commit, d.from_commit, d.to_value, m.from_namespace, m.from_role,
                        m.from_content_format, m.from_content
                 FROM dolt_diff_state d
                 JOIN dolt_log l ON l.commit_hash = d.to_commit
                 JOIN dolt_diff_messages m ON m.to_commit = d.to_commit AND m.from_commit = d.from_commit
                 WHERE d.to_key = ");
            query.push_bind(key.as_bytes()).push(" AND m.to_sequence = ").push_bind(sequence)
                .push(" AND m.from_sequence = ").push_bind(sequence)
                .push(" AND m.from_namespace = m.to_namespace");
            // Preserve the existing bounded SQL path for plain stores. A
            // sealed proof can only be filtered in this owner, so consume
            // the ordered stream until the same eligible budget fills.
            if self.pool.values.sealed() {
                query.push(" ORDER BY l.commit_order DESC");
            } else {
                query.push(" AND JSON_UNQUOTE(JSON_EXTRACT(d.to_value, '$.parent')) = d.from_commit ORDER BY l.commit_order DESC LIMIT ")
                    .push_bind(i64::try_from(limit + 1)?);
            }
            let mut rows = query.build().fetch(self.pool.as_ref());
            let mut entries = Vec::new();
            let mut budget = SessionSourceBudget::new(limit);
            let mut truncated = false;
            while let Some(row) = rows.try_next().await? {
                crate::pool::advanced();
                let prior = String::from_utf8(row.try_get("from_namespace")?)?;
                ensure!(private_owner(&prior) == Some((scope, mode, actor)), "edit evidence belongs to a different note");
                let raw = self.pool.values.read(Cell::State(key.as_bytes()), row.try_get("to_value")?)?;
                let proof: EditProof = serde_json::from_str(&raw)?;
                if self.pool.values.physical(&proof.parent) != row.try_get::<String,_>("from_commit")? {
                    continue;
                }
                let message = decode_message(
                    String::from_utf8(row.try_get("from_role")?)?,
                    &row.try_get::<String,_>("from_content_format")?,
                    &self.pool.values.read(Cell::Message(sequence), row.try_get("from_content")?)?,
                )?;
                let entry = NoteEdit {
                    revision: self.pool.values.logical(row.try_get("to_commit")?).to_owned(),
                    editor: proof.editor,
                    previous: message.plain_text().context("historical note is not text")?.into(),
                };
                if !budget.try_include(serde_json::to_vec(&entry)?.len())? {
                    truncated = true;
                    break;
                }
                entries.push(entry);
            }
            Ok::<_,anyhow::Error>(NoteEdits { entries, truncated })
        }).await.context("note history read stalled")?
    }
}

pub(in crate::store) async fn revise(
    codec: &Values,
    tx: &mut Transaction<'_, MySql>,
    request: RevisionRequest,
) -> Result<()> {
    let RevisionRequest {
        scope,
        mode,
        actor,
        namespace,
        editor,
        text,
    } = request;
    let layout = read_layout(codec, tx, &scope, mode).await?;
    ensure!(
        layout.layout.resolve(&scope, mode, &actor)?.notes == namespace,
        "note layout changed"
    );
    let sequence = editor.sequence()?;
    let members = membership(
        codec,
        tx,
        &scope,
        mode,
        matches!(editor, Editor::Person { .. }),
    )
    .await?;
    let part = members.parts.iter().find(|part| part.id == actor);
    let (author, expected, selector) = match editor {
        Editor::Part {
            reference,
            selector,
            ..
        } => {
            ensure!(
                part.is_some_and(|part| part.active),
                "note owner is inactive"
            );
            (NoteEditor::Part, Some(reference), selector)
        }
        Editor::Person { expected, .. } => {
            ensure!(
                part.is_some() || members.relationships.iter().any(|peer| peer.id == actor),
                "note owner is no longer retained"
            );
            (NoteEditor::Person, expected, None)
        }
    };
    let row = sqlx::query("SELECT role, content_format, content, item_origin FROM messages WHERE namespace = ? AND sequence = ? FOR UPDATE")
        .bind(namespace.as_bytes()).bind(sequence).fetch_optional(Observed(tx)).await?
        .context("current private note is unavailable")?;
    let role = String::from_utf8(row.try_get("role")?)?;
    ensure!(
        role != "transfer",
        "shared wording cannot be edited. You can forget the transfer"
    );
    ensure!(
        author == NoteEditor::Person || role == "note",
        "only personal notes can be revised by a part"
    );
    if let Some(origin) = items::origin(
        &namespace,
        codec.optional(Cell::Origin(sequence), row.try_get("item_origin")?)?,
    )? {
        ensure!(
            origin.owner == actor
                && (author == NoteEditor::Person
                    || selector
                        .as_ref()
                        .and_then(|s| s.decide(&origin))
                        .is_some_and(|d| d.standing == kuru_core::items::Standing::Aware)),
            "current private note is unavailable"
        );
    }
    let previous = decode_message(
        role,
        &row.try_get::<String, _>("content_format")?,
        &codec.read(Cell::Message(sequence), row.try_get("content")?)?,
    )?;
    let previous = previous.plain_text().context("private note is not text")?;
    ensure!(
        expected.is_none_or(|expected| expected == note_reference(&namespace, sequence, previous)),
        "private note has changed"
    );
    ensure!(text != previous, "note revision has no change");
    let key = correction_key(&scope, mode, &actor, sequence);
    let parent = sqlx::query_scalar("SELECT DOLT_HASHOF('HEAD')")
        .fetch_one(Observed(tx))
        .await?;
    let marker = edit_marker(key, sequence, &text, author, parent)?;
    let result = sqlx::query(
        "UPDATE messages SET content_format = ?, content = ? WHERE namespace = ? AND sequence = ?",
    )
    .bind(TEXT_FORMAT)
    .bind(codec.write(Cell::Message(sequence), &text)?)
    .bind(namespace.as_bytes())
    .bind(sequence)
    .execute(Observed(tx))
    .await?;
    ensure!(result.rows_affected() == 1, "private note was not revised");
    digests::changed(codec, tx, &namespace, sequence, &text).await?;
    versioned_state::upsert(codec, tx, true, vec![marker]).await
}
