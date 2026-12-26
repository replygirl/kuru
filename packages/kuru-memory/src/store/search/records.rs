//! Select metadata first. An actor's SQL predicate names only granted
//! streams. A second read fetches the wording of admitted rows.
use super::*;
use kuru_core::{
    ActorLocations, MemoryLayout, StateKeys, items::Standing, visibility::summary_namespace,
};
use sqlx::{MySql, QueryBuilder, mysql::MySqlRow};

const BATCH: usize = 128;

struct Candidate {
    namespace: String,
    role: String,
    mode: Option<Mode>,
    owner: String,
    session: Option<String>,
    stream: MessageStream,
    kind: SearchKind,
}

impl Candidate {
    fn id(&self, scope: &str, sequence: i64) -> MessageId {
        MessageId {
            namespace: MessageNamespace {
                history_scope: scope.to_owned(),
                stream: self.stream.clone(),
            },
            sequence,
        }
    }

    fn words(
        self,
        scope: &str,
        sequence: i64,
        content: String,
        format: &str,
        matches: &mut Matches<'_>,
    ) -> Result<()> {
        let kind = self.kind;
        let mut owner = self.owner.clone();
        let mut mode = self.mode;
        let mut session = self.session.clone();
        let (address, words) = if kind == SearchKind::Profile {
            let entry =
                profile::decode_entry(&self.namespace, sequence, self.role.as_bytes(), &content)?;
            if let profile::ProfileAuthor::Part {
                actor,
                mode: m,
                session: s,
                ..
            } = entry.record.author
            {
                owner = actor;
                mode = Some(m);
                session = Some(s);
            }
            (
                SearchAddress::Profile {
                    reference: entry.reference,
                },
                entry.record.value.text,
            )
        } else {
            let id = self.id(scope, sequence);
            let message = decode_message(self.role.clone(), format, &content)?;
            let words = if kind == SearchKind::Report {
                let report: reports::TimedReport =
                    serde_json::from_str(message.plain_text().context("unreadable state report")?)?;
                mode = Some(report.mode);
                owner = report.identity;
                ensure!(
                    StateKeys::for_mode(scope, report.mode).report_timeline(&owner)
                        == self.namespace,
                    "state report location changed"
                );
                reports::TimedReport::checked(&message, report.mode, &owner, session.as_deref())?
                    .report
                    .note
            } else {
                let Some(text) = searchable(&message, kind) else {
                    return Ok(());
                };
                text
            };
            (SearchAddress::Message { id }, words)
        };
        matches.offer(
            Record {
                sequence,
                address,
                kind,
                mode,
                owner,
                session,
                within: None,
                words,
            },
            (kind == SearchKind::Message).then_some(self.role.as_str()),
        )
    }
}

fn tool_words(value: &Value, words: &mut Vec<String>) {
    match value {
        Value::String(text) => words.push(text.clone()),
        Value::Array(parts) => {
            for part in parts {
                tool_words(part, words)
            }
        }
        Value::Object(fields) => {
            // A tool result can contain structured MCP content. Never index
            // an encoded image, private continuation receipt or JSON key.
            if matches!(
                value.get("type").and_then(Value::as_str),
                Some("image" | "audio" | "reasoning" | "reasoning_summary")
            ) || value.get("private").and_then(Value::as_bool) == Some(true)
                || (fields.contains_key("uri") && fields.contains_key("blob"))
            {
                return;
            }
            for (key, item) in fields {
                if !matches!(
                    key.as_str(),
                    "data_base64"
                        | "image_url"
                        | "blob"
                        | "data"
                        | "base64"
                        | "arguments"
                        | "reasoning"
                        | "reasoning_summary"
                        | "encrypted_content"
                        | "continuation"
                        | "call_id"
                        | "type"
                ) {
                    tool_words(item, words);
                }
            }
        }
        _ => {}
    }
}

fn tool_text(text: &str, words: &mut Vec<String>) {
    if text.trim_start().starts_with(['{', '['])
        && let Ok(data) = serde_json::from_str(text)
    {
        tool_words(&data, words)
    } else {
        words.push(text.into())
    }
}

pub(super) fn searchable(message: &Message, kind: SearchKind) -> Option<String> {
    if message.role == "outside-mcp" {
        // Private outside mail stores an envelope for routing. Only the
        // message's text parts were said by the sender.
        let outside: Value = serde_json::from_str(message.plain_text()?).ok()?;
        let parts = outside["envelope"]["parts"].as_array()?;
        return Some(
            parts
                .iter()
                .filter_map(|part| part["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
    // Mixed historical calls may have companion text which repeats a
    // private argument. The public answer has its own transcript record.
    if message
        .blocks
        .iter()
        .any(|b| matches!(b, ContentBlock::ToolUse { .. }))
    {
        return None;
    }
    let mut parts = Vec::new();
    for block in &message.blocks {
        match block {
            ContentBlock::Text { text } if kind == SearchKind::Tool => tool_text(text, &mut parts),
            ContentBlock::Text { text } => parts.push(text.clone()),
            ContentBlock::ToolResult { output, .. } if kind == SearchKind::Tool => match output {
                Value::String(text) => tool_text(text, &mut parts),
                other => tool_words(other, &mut parts),
            },
            _ => {}
        }
    }
    (!parts.is_empty()).then(|| parts.join("\n"))
}

fn optional_text(row: &MySqlRow, key: &str) -> Result<Option<String>> {
    row.try_get::<Option<Vec<u8>>, _>(key)?
        .map(String::from_utf8)
        .transpose()
        .map_err(Into::into)
}

#[derive(Default)]
struct Layouts(BTreeMap<Mode, MemoryLayout>);

impl Layouts {
    async fn resolve(
        &mut self,
        pool: &MemoryPool,
        scope: &str,
        mode: Mode,
        owner: &str,
    ) -> Result<ActorLocations> {
        if let std::collections::btree_map::Entry::Vacant(slot) = self.0.entry(mode) {
            let key = layout::PublishedLayout::key(scope, mode);
            let stored: Option<String> =
                sqlx::query_scalar("SELECT value FROM state WHERE `key` = ?")
                    .bind(key.as_bytes())
                    .fetch_optional(pool)
                    .await?;
            crate::pool::advanced();
            slot.insert(
                layout::PublishedLayout::decode(
                    pool.values
                        .optional(Cell::State(key.as_bytes()), stored)?
                        .as_deref()
                        .map(serde_json::from_str)
                        .transpose()?,
                )?
                .layout,
            );
        }
        self.0[&mode].resolve(scope, mode, owner)
    }
}

impl Scan<'_> {
    async fn allowed(&self, layouts: &mut Layouts) -> Result<Vec<(String, Option<String>)>> {
        let mut paths = Vec::new();
        let Some(actor) = self.actor else {
            return Ok(paths);
        };
        if self.scope.starts_with("personal/") {
            if actor.notes {
                paths.push((
                    format!("{}/{}/notes/{}", self.scope, actor.mode, actor.actor),
                    None,
                ));
            }
            if actor.profile.is_some() {
                paths.push((format!("{}/profile", self.scope), None));
            }
        } else {
            let paths_for_actor = layouts
                .resolve(self.pool, self.scope, actor.mode, &actor.actor)
                .await?;
            if actor.history {
                paths.push((paths_for_actor.history, Some(actor.session.clone())));
            }
            if actor.notes {
                paths.push((paths_for_actor.notes, None));
            }
            if actor.timeline {
                paths.push((
                    StateKeys::for_mode(self.scope, actor.mode).report_timeline(&actor.actor),
                    (!actor.cross_session).then(|| actor.session.clone()),
                ));
            }
        }
        Ok(paths)
    }

    /// Reconstruct a logical stream for each selected physical location.
    /// Old plain streams remain searchable by the person only.
    async fn candidate(&self, row: &MySqlRow, layouts: &mut Layouts) -> Result<Option<Candidate>> {
        let namespace = String::from_utf8(row.try_get("namespace")?)?;
        let role = String::from_utf8(row.try_get("role")?)?;
        let mut session = optional_text(row, "session_id")?;
        let mut kind = match role.as_str() {
            "user" | "assistant" | "outside-mcp" => SearchKind::Message,
            "tool" => SearchKind::Tool,
            // Shared words stay hidden from parts by the origin check below.
            "note" | "dream" | "transfer" => SearchKind::Note,
            "state_report.v1" => SearchKind::Report,
            k if self.scope.starts_with("personal/")
                && profile::readable(Some(
                    self.actor
                        .and_then(|a| a.profile)
                        .unwrap_or(ProfileRead::Current),
                ))
                .contains(&k) =>
            {
                SearchKind::Profile
            }
            _ => return Ok(None),
        };
        if kind == SearchKind::Note {
            if let Some(origin) = items::row_origin(
                &self.pool.values,
                &namespace,
                &role,
                row,
                migrations::CURRENT_VERSION,
            )? && let Some(actor) = self.actor
                && (origin.transfer.is_some()
                    || !actor
                        .items
                        .as_ref()
                        .and_then(|policy| policy.decide(&origin))
                        .is_some_and(|d| {
                            matches!(d.standing, Standing::Aware | Standing::Unattended)
                        }))
            {
                return Ok(None);
            }
            if let Some(derived) = episodes::row_mark(
                &self.pool.values,
                &namespace,
                &role,
                row,
                migrations::CURRENT_VERSION,
            )? {
                kind = match *derived {
                    episodes::Derived::Episode { .. } => SearchKind::Episode,
                    episodes::Derived::Digest { .. } => SearchKind::Digest,
                };
            }
        }
        if !self.matches.wants(kind) {
            return Ok(None);
        }
        let mut mode = None;
        let mut owner = role.clone();
        let mut stream = MessageStream::Named {
            name: namespace.clone(),
        };
        let notes = matches!(
            kind,
            SearchKind::Note | SearchKind::Episode | SearchKind::Digest
        );
        if let Some((scope, m, id)) = layout::private_owner(&namespace) {
            if scope != self.scope || self.scope.starts_with("personal/") {
                return Ok(None);
            }
            let current = layouts.resolve(self.pool, scope, m, id).await?;
            owner = id.to_owned();
            mode = Some(m);
            stream = if notes && namespace == current.notes {
                MessageStream::Notes {
                    mode: m,
                    owner: owner.clone(),
                }
            } else if !notes && namespace == current.history {
                MessageStream::History {
                    mode: m,
                    owner: owner.clone(),
                }
            } else {
                return Ok(None);
            };
        } else if let Some(tail) = namespace
            .strip_prefix(self.scope)
            .and_then(|n| n.strip_prefix('/'))
        {
            if tail == "profile" && kind == SearchKind::Profile {
                owner = "you".into();
            } else if let Some(id) = tail.strip_prefix("transcript/") {
                if self.actor.is_some() || session.as_ref().is_some_and(|s| s != id) {
                    return Ok(None);
                }
                session = Some(id.to_owned());
            } else if let Some((prefix, rest)) = tail.split_once('/')
                && let Ok(m) = prefix.parse::<Mode>()
            {
                mode = Some(m);
                if let Some(id) = rest.strip_prefix("notes/")
                    && notes
                    && self.scope.starts_with("personal/")
                {
                    crate::personal::check_namespace(self.scope, &namespace)?;
                    owner = id.into();
                    stream = MessageStream::Notes {
                        mode: m,
                        owner: owner.clone(),
                    };
                } else if let Some(name) = rest.strip_prefix("stores/")
                    && notes
                    && self.actor.is_none()
                {
                    owner = format!("store/{name}");
                } else if kind != SearchKind::Report || !rest.ends_with("/timeline") {
                    return Ok(None);
                }
            } else {
                return Ok(None);
            }
        } else if self.actor.is_some()
            || self.scope.starts_with("personal/")
            || namespace.starts_with("project/")
            || namespace.starts_with("personal/")
        {
            return Ok(None);
        } else {
            owner = namespace.clone();
        }
        if !matches!(kind, SearchKind::Profile | SearchKind::Report)
            && !self.matches.accepts(kind, Some(&owner), session.as_deref())
        {
            return Ok(None);
        }
        Ok(Some(Candidate {
            namespace,
            role,
            mode,
            owner,
            session,
            stream,
            kind,
        }))
    }

    pub(super) async fn records(&mut self) -> Result<()> {
        let mut layouts = Layouts::default();
        let paths = self.allowed(&mut layouts).await?;
        if self.actor.is_some() && paths.is_empty()
            || self
                .matches
                .ticket
                .as_ref()
                .is_some_and(|t| t.summary.is_some())
        {
            return Ok(());
        }
        // Legacy imports can retain the entire signed sequence range.
        let mut from = self
            .matches
            .ticket
            .as_ref()
            .map_or(i64::MIN, |t| t.sequence);
        while from <= self.through {
            let mut q = QueryBuilder::<MySql>::new(
                "SELECT sequence, namespace, session_id, role, IF(OCTET_LENGTH(item_origin)>",
            );
            q.push_bind(i64::try_from(
                self.pool.values.stored_len(items::MAX_ORIGIN),
            )?)
            .push(", '', item_origin) AS item_origin, IF(OCTET_LENGTH(derived)>")
            .push_bind(i64::try_from(
                self.pool.values.stored_len(episodes::MAX_DERIVED),
            )?)
            .push(", '', derived) AS derived FROM messages WHERE sequence >= ")
            .push_bind(from)
            .push(" AND sequence <= ")
            .push_bind(self.through);
            if !paths.is_empty() {
                q.push(" AND (");
                for (index, (path, session)) in paths.iter().enumerate() {
                    if index != 0 {
                        q.push(" OR ");
                    }
                    q.push("(namespace = ").push_bind(path.as_bytes());
                    if let Some(session) = session {
                        q.push(" AND session_id = ").push_bind(session.as_bytes());
                    }
                    q.push(")");
                }
                q.push(")");
            }
            q.push(" ORDER BY sequence LIMIT ")
                .push_bind(i64::try_from(BATCH)?);
            let rows = q.build().fetch_all(self.pool).await?;
            crate::pool::advanced();
            if rows.is_empty() {
                break;
            }
            let mut eligible = BTreeMap::new();
            for row in &rows {
                from = row.try_get("sequence")?;
                if let Some(candidate) = self.candidate(row, &mut layouts).await? {
                    eligible.insert(from, candidate);
                }
            }
            if !eligible.is_empty() {
                self.read_entries(eligible).await?;
            }
            if rows.len() < BATCH || from == i64::MAX {
                break;
            }
            tokio::task::yield_now().await;
            from += 1;
        }
        Ok(())
    }

    async fn read_entries(&mut self, mut eligible: BTreeMap<i64, Candidate>) -> Result<()> {
        let mut q = QueryBuilder::<MySql>::new(
            "SELECT sequence, content_format, IF(OCTET_LENGTH(content) <= ",
        );
        q.push_bind(i64::try_from(
            self.pool.values.stored_len(MAX_SESSION_SOURCE_BYTES),
        )?)
        .push(", content, NULL) AS content FROM messages WHERE sequence IN (");
        let mut ids = q.separated(", ");
        for sequence in eligible.keys() {
            ids.push_bind(*sequence);
        }
        ids.push_unseparated(") ORDER BY sequence");
        let statement = q.build();
        let mut rows = statement.fetch(self.pool);
        while let Some(row) = rows.try_next().await? {
            let sequence = row.try_get("sequence")?;
            let candidate = eligible.remove(&sequence).context("search row changed")?;
            let raw = row
                .try_get::<Option<String>, _>("content")?
                .context("search source exceeds read budget")?;
            let content = self.pool.values.read(Cell::Message(sequence), raw)?;
            candidate.words(
                self.scope,
                sequence,
                content,
                &row.try_get::<String, _>("content_format")?,
                &mut self.matches,
            )?;
            crate::pool::advanced();
        }
        ensure!(eligible.is_empty(), "search selection changed");
        Ok(())
    }
}

impl Scan<'_> {
    pub(super) async fn summaries(&mut self) -> Result<()> {
        if !self.matches.wants(SearchKind::Summary)
            || self
                .matches
                .ticket
                .as_ref()
                .is_some_and(|t| t.summary.is_none())
        {
            return Ok(());
        }
        let mut q = QueryBuilder::<MySql>::new(CURRENT_SUMMARIES);
        q.push(" WHERE s.through_sequence <= ")
            .push_bind(self.through);
        if let Some(actor) = self.actor {
            if !actor.history {
                return Ok(());
            }
            let location = Layouts::default()
                .resolve(self.pool, self.scope, actor.mode, &actor.actor)
                .await?
                .history;
            q.push(" AND s.actor_namespace = ")
                .push_bind(location.as_bytes().to_vec())
                .push(" AND s.summary_namespace = ")
                .push_bind(summary_namespace(&location).into_bytes())
                .push(" AND s.source_namespace = ")
                .push_bind(location.into_bytes());
            if !actor.cross_session {
                q.push(" AND s.session_id = ")
                    .push_bind(actor.session.as_bytes());
            }
        }
        if let Some(summary) = self
            .matches
            .ticket
            .as_ref()
            .and_then(|t| t.summary.as_ref())
        {
            q.push(" AND s.summary_id = ").push_bind(summary.clone());
        }
        let statement = q.build();
        let mut rows = statement.fetch(self.pool);
        while let Some(row) = rows.try_next().await? {
            crate::pool::advanced();
            let ContextSummaryItem { summary_id, record } =
                decode_context_summary_item(&self.pool.values, &row)?;
            let (mode, owner) = match layout::private_owner(&record.actor_namespace) {
                Some((scope, m, id)) if scope == self.scope => (Some(m), id.to_owned()),
                Some(_) => continue,
                None if self.actor.is_none()
                    && !record.actor_namespace.starts_with("personal/")
                    && !record.actor_namespace.starts_with("project/") =>
                {
                    (None, record.actor_namespace.clone())
                }
                None => continue,
            };
            let words = record.summary;
            self.matches.offer(
                Record {
                    sequence: record.through_sequence,
                    address: SearchAddress::Summary { id: summary_id },
                    owner,
                    mode,
                    kind: SearchKind::Summary,
                    session: Some(record.session_id),
                    within: None,
                    words,
                },
                None,
            )?;
        }
        Ok(())
    }
}
