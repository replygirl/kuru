//! Only settled entries from the caller's public session are searchable
//! by an actor. Match against the same hook projection as normal context.
//! The authoritative public chain establishes order, while sequence numbers
//! from its raw stream preserve the ordinary MessageId.
use super::*;
use crate::{addition_rewrite_key, pre_turn_rewrite_key};

pub const PRE_TURN_REWRITE_FORMAT: u64 = 1;
impl PublicTurnRecord {
    /// Apply a stored rewrite to user input for provider-visible surfaces.
    pub fn visible_input(
        &self,
        key: &str,
        rewrite: Option<Value>,
        user: &Message,
        addition: Option<usize>,
    ) -> Result<Message> {
        let Some(rewrite) = rewrite else {
            ensure!(addition.is_none(), "added input lacks its private rewrite");
            return Ok(user.clone());
        };
        ensure!(
            rewrite["format"] == PRE_TURN_REWRITE_FORMAT
                && rewrite["session_id"] == self.origin_session_id.as_str()
                && rewrite["turn_id"] == self.turn_id.as_str()
                && addition
                    .is_none_or(|index| rewrite["addition"] == index && rewrite["cleared"] != true),
            "pre-turn rewrite record {key} does not match public turn {} (node {})",
            self.turn_id,
            self.node_id
        );
        // A tombstone: the latest attempt of this turn sent the original input.
        if rewrite["cleared"] == true {
            return Ok(user.clone());
        }
        let input = rewrite["input"].as_str().with_context(|| {
        format!(
            "pre-turn rewrite record {key} for public turn {} (node {}) lacks its rewritten input",
            self.turn_id, self.node_id
        )
    })?;
        let mut projected = user.clone();
        let [kuru_core::ContentBlock::Text { text }, following @ ..] =
            projected.blocks.as_mut_slice()
        else {
            anyhow::bail!("pre-turn rewrite requires a text-led user entry");
        };
        ensure!(
            following
                .iter()
                .all(|block| matches!(block, kuru_core::ContentBlock::Image { .. })),
            "pre-turn rewrite would obscure structured user input"
        );
        input.clone_into(text);
        Ok(projected)
    }
}

struct Entry {
    raw: Message,
    projected: Option<Message>,
    owner: String,
}

/// One session's raw rows, read newest first beside the public chain. A fork
/// refers to its source's turns, so their rows stay in the source's stream.
struct Stream {
    session: String,
    namespace: String,
    before: i64,
}

fn raw_rows(turn: &PublicTurnRecord) -> usize {
    // Each addition writes one row. An answered question also writes the user's reply.
    let additions = turn.additions();
    let replies = additions
        .iter()
        .filter(|input| input.question.is_some() && !input.text.is_empty())
        .count();
    usize::from(turn.user_entry.is_some()) + additions.len() + replies + turn.terminal_entries.len()
}

impl Scan<'_> {
    async fn project(
        &self,
        turn: &PublicTurnRecord,
        user: &Message,
        addition: Option<usize>,
    ) -> Result<Message> {
        let key = match addition {
            None => pre_turn_rewrite_key(self.scope, &turn.node_id),
            Some(i) => addition_rewrite_key(self.scope, &turn.node_id, i),
        };
        let raw: Option<String> = sqlx::query_scalar("SELECT value FROM state WHERE `key` = ?")
            .bind(key.as_bytes())
            .fetch_optional(self.pool)
            .await?;
        crate::pool::advanced();
        let rewrite = self
            .pool
            .values
            .optional(Cell::State(key.as_bytes()), raw)?
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?;
        turn.visible_input(&key, rewrite, user, addition)
    }

    async fn entries(&self, turn: PublicTurnRecord, out: &mut Vec<Entry>) -> Result<()> {
        let settled = turn.settlement != PublicTurnSettlement::Pending;
        let first = out.len();
        if let Some(user) = &turn.user_entry {
            let projected = if !settled {
                None
            } else if turn.kind == PublicTurnKind::ShellEvidence {
                Some(user.clone())
            } else {
                Some(self.project(&turn, user, None).await?)
            };
            out.push(Entry {
                raw: user.clone(),
                projected,
                owner: "user".into(),
            });
        }
        for at in 0..=turn.terminal_entries.len() {
            if let Some(inputs) = &turn.added_inputs
                && at == usize::from(inputs.after_terminal_entries)
            {
                for (index, addition) in inputs.entries.iter().enumerate() {
                    if let Some(question) = &addition.question {
                        // The owner field says who asked. A caller can leave
                        // that out for a reader, but not a name in the text.
                        let shown = question.unattributed().messages(&addition.text);
                        for (message, shown) in
                            question.messages(&addition.text).into_iter().zip(shown)
                        {
                            out.push(Entry {
                                owner: if message.role == "user" {
                                    "user".into()
                                } else {
                                    question.actor.clone()
                                },
                                projected: settled.then_some(shown),
                                raw: message,
                            });
                        }
                        continue;
                    }
                    let user = Message::text("user", &addition.text);
                    let projected = if !settled {
                        None
                    } else if addition.rewritten {
                        Some(self.project(&turn, &user, Some(index)).await?)
                    } else {
                        Some(user.clone())
                    };
                    out.push(Entry {
                        raw: user,
                        projected,
                        owner: "user".into(),
                    });
                }
            }
            if let Some(message) = turn.terminal_entries.get(at) {
                out.push(Entry {
                    raw: message.clone(),
                    projected: settled.then(|| message.clone()),
                    owner: turn
                        .speaker_id
                        .clone()
                        .unwrap_or_else(|| message.role.clone()),
                });
            }
        }
        out[first..].reverse();
        Ok(())
    }

    fn public(
        &mut self,
        actor: &Principal,
        (session, namespace): (&str, &str),
        sequence: i64,
        owner: String,
        message: Message,
    ) -> Result<()> {
        if sequence > self.through
            || self
                .matches
                .ticket
                .as_ref()
                .is_some_and(|t| t.sequence != sequence)
            || !matches!(message.role.as_str(), "user" | "assistant")
        {
            return Ok(());
        }
        let kind = SearchKind::Message;
        let Some(words) = records::searchable(&message, kind) else {
            return Ok(());
        };
        let id = MessageId {
            namespace: MessageNamespace {
                history_scope: self.scope.to_owned(),
                stream: MessageStream::Named {
                    name: namespace.into(),
                },
            },
            sequence,
        };
        self.matches.offer(
            Record {
                address: SearchAddress::Message { id },
                sequence,
                kind,
                mode: None,
                owner,
                session: Some(session.to_owned()),
                within: Some(actor.session.clone()),
                words,
            },
            Some(&message.role),
        )
    }

    /// The source can have grown since it was forked. Count the raw rows its
    /// own chain wrote after the inherited turn to find where that turn's rows
    /// start. Matching wording alone could pick a later repetition.
    async fn inherited(&self, turn: &PublicTurnRecord, head: &str) -> Result<Stream> {
        let session = turn.origin_session_id.clone();
        let namespace = format!("{}/transcript/{session}", self.scope);
        let proof = StdMutex::new(None);
        let mut cursor = None;
        let mut later = 0;
        'chain: loop {
            let page = session_read::transcript_page(
                self.pool,
                "main",
                head,
                &proof,
                &session,
                cursor.as_ref(),
                32,
            )
            .await?;
            if cursor.is_none() {
                later += page.pending.as_ref().map_or(0, raw_rows);
            }
            for entry in &page.records {
                match entry {
                    PublicTranscriptEntry::Turn { record } if record.node_id == turn.node_id => {
                        break 'chain;
                    }
                    PublicTranscriptEntry::Turn { record }
                        if record.origin_session_id == session =>
                    {
                        later += raw_rows(record);
                    }
                    _ => bail!("inherited turn is missing from its source"),
                }
            }
            cursor = page.next;
            ensure!(
                cursor.is_some(),
                "inherited turn is missing from its source"
            );
        }
        let before = if later == 0 {
            i64::MAX
        } else {
            sqlx::query_scalar("SELECT sequence FROM messages WHERE namespace = ? ORDER BY sequence DESC LIMIT 1 OFFSET ?")
                .bind(namespace.as_bytes())
                .bind(i64::try_from(later - 1)?)
                .fetch_optional(self.pool)
                .await?
                .context("missing transcript source")?
        };
        crate::pool::advanced();
        Ok(Stream {
            session,
            namespace,
            before,
        })
    }

    /// The chain gives the order. Each entry must be the next raw row.
    async fn take(
        &mut self,
        actor: &Principal,
        stream: &mut Stream,
        entries: Vec<Entry>,
    ) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let mut rows=sqlx::query("SELECT sequence, role, content, content_format FROM messages WHERE namespace=? AND sequence < ? ORDER BY sequence DESC LIMIT ?")
            .bind(stream.namespace.as_bytes()).bind(stream.before).bind(i64::try_from(entries.len())?).fetch(self.pool);
        for entry in entries {
            let row = rows
                .try_next()
                .await?
                .context("missing transcript source")?;
            let sequence = row.try_get("sequence")?;
            stream.before = sequence;
            let content = self
                .pool
                .values
                .read(Cell::Message(sequence), row.try_get("content")?)?;
            let raw = decode_message(
                String::from_utf8(row.try_get("role")?)?,
                &row.try_get::<String, _>("content_format")?,
                &content,
            )?;
            ensure!(raw == entry.raw, "public transcript source changed");
            if let Some(message) = entry.projected {
                self.public(
                    actor,
                    (&stream.session, &stream.namespace),
                    sequence,
                    entry.owner,
                    message,
                )?;
            }
            crate::pool::advanced();
        }
        Ok(())
    }

    pub(super) async fn transcript(&mut self, actor: &Principal, head: &str) -> Result<()> {
        if self
            .matches
            .ticket
            .as_ref()
            .is_some_and(|t| t.summary.is_some())
            || self.matches.reopened()
        {
            return Ok(());
        }
        let Some(catalog) = session_read::catalog_record(self.pool, &actor.session).await? else {
            return Ok(());
        };
        crate::pool::advanced();
        let mut stream = Stream {
            session: actor.session.clone(),
            namespace: format!("{}/transcript/{}", self.scope, actor.session),
            before: i64::MAX,
        };
        let proof = StdMutex::new(None);
        let mut cursor = None;
        loop {
            let page = session_read::transcript_page(
                self.pool,
                "main",
                head,
                &proof,
                &actor.session,
                cursor.as_ref(),
                32,
            )
            .await?;
            let mut entries = Vec::new();
            if cursor.is_none()
                && let Some(pending) = page.pending
            {
                self.entries(pending, &mut entries).await?;
            }
            for entry in page.records {
                match entry {
                    PublicTranscriptEntry::Turn { record } => {
                        if record.origin_session_id != stream.session {
                            self.take(actor, &mut stream, std::mem::take(&mut entries))
                                .await?;
                            stream = self.inherited(&record, head).await?;
                        }
                        self.entries(record, &mut entries).await?;
                    }
                    PublicTranscriptEntry::Legacy { sequence, message } => {
                        let prefix = catalog
                            .legacy_prefix
                            .as_ref()
                            .context("missing legacy transcript source")?;
                        self.public(
                            actor,
                            (&prefix.source_session_id, &prefix.namespace),
                            sequence,
                            message.role.clone(),
                            message,
                        )?
                    }
                }
            }
            self.take(actor, &mut stream, entries).await?;
            cursor = page.next;
            if cursor.is_none()
                || self
                    .matches
                    .ticket
                    .as_ref()
                    .is_some_and(|t| t.sequence >= stream.before)
            {
                break;
            }
        }
        Ok(())
    }
}
