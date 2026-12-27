//! Literal composer submissions have their own session-attributed stream.
//! They are never reconstructed from transcripts or private actor messages.

use super::*;

pub const MAX_COMPOSER_INPUT_BYTES: usize = 128 * 1024;
const MAX_CURRENT: usize = 32;
const MAX_ENTRIES: usize = 128;
const MAX_BYTES: usize = 512 * 1024;
pub(crate) const ROLE: &str = "composer";

pub(crate) fn namespace(scope: &str) -> String {
    format!("{scope}/composer/prompts")
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ComposerPrompt {
    pub session_id: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ComposerHistory {
    pub prompts: Vec<ComposerPrompt>,
    pub limited: bool,
}

pub(crate) fn validate_prompt(text: &str) -> Result<()> {
    ensure!(
        text.len() <= MAX_COMPOSER_INPUT_BYTES && !text.trim().is_empty(),
        "invalid composer prompt length"
    );
    Ok(())
}

impl MemoryStore {
    pub(crate) async fn composer_history(&self, session_id: &str) -> Result<ComposerHistory> {
        self.readable()?;
        ensure!(
            self.branch == "main",
            "composer history requires live memory"
        );
        session_identity("session identity", session_id, 128)?;
        let namespace = namespace(self.history_scope());
        let mut history = ComposerHistory::default();
        let mut remaining = MAX_BYTES;
        // One transaction gives both indexed reads the same catalog snapshot.
        // Limit each suffix before delivery, without sorting the full history
        // by an expression or issuing one request per session.
        const CURRENT: &str = "SELECT m.session_id, m.sequence, m.role, m.content_format, m.content
            FROM messages m JOIN session_catalog c ON c.session_id = m.session_id
            WHERE m.namespace = ? AND m.session_id = ? AND c.lifecycle_state = 'active'
            ORDER BY m.sequence DESC LIMIT ?";
        const OTHERS: &str = "SELECT m.session_id, m.sequence, m.role, m.content_format, m.content
            FROM messages m JOIN session_catalog c ON c.session_id = m.session_id
            WHERE m.namespace = ? AND m.session_id <> ? AND c.lifecycle_state = 'active'
            ORDER BY m.sequence DESC LIMIT ?";
        let mut transaction = self.pool.begin().await?;
        for (query, count) in [(CURRENT, MAX_CURRENT), (OTHERS, MAX_ENTRIES)] {
            let limit = count - history.prompts.len();
            let mut rows = sqlx::query(query)
                .bind(namespace.as_bytes())
                .bind(session_id.as_bytes())
                .bind(i64::try_from(limit + 1)?)
                .fetch(&mut *transaction);
            while let Some(row) = crate::pool::within(QUERY_TIMEOUT, rows.try_next())
                .await
                .context("composer history row unavailable")??
            {
                if history.prompts.len() == count {
                    history.limited = true;
                    break;
                }
                let id = String::from_utf8(row.try_get::<Vec<u8>, _>("session_id")?)?;
                session_identity("session identity", &id, 128)?;
                let message = decode_session_source_row(&self.pool.values, &row, 0)?.message;
                ensure!(message.role == ROLE, "invalid composer record");
                let text = message.plain_text().context("invalid composer text")?;
                validate_prompt(text)?;
                let Some(bytes) = remaining.checked_sub(text.len()) else {
                    history.limited = true;
                    break;
                };
                remaining = bytes;
                history.prompts.push(ComposerPrompt {
                    session_id: id,
                    text: text.to_owned(),
                });
            }
        }
        transaction.commit().await?;
        Ok(history)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate as kuru_memory;

    #[tokio::test]
    async fn composer_history_bounds_whole_entries_and_follows_catalog_lifecycle() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let memory = crate::MemoryStore::temporary().await?;
            let created = memory.create_session("focus", Mode::Ifs, "focus").await?;
            memory.create_session("older", Mode::Ifs, "older").await?;
            ensure!(memory.append_composer_prompt("focus", " \t").await.is_err());
            ensure!(memory.composer_history("invalid\n").await.is_err());
            let full = "a".repeat(MAX_COMPOSER_INPUT_BYTES);
            ensure!(
                memory
                    .append_composer_prompt("focus", &format!("{full}x"))
                    .await
                    .is_err()
            );
            memory
                .append_composer_prompt("older", "last in another session")
                .await?;
            let stream = namespace(&crate::store::temporary_scope());
            let rows = (0..=MAX_CURRENT)
                .map(|i| Message::text(ROLE, format!("prompt {i}")))
                .collect::<Vec<_>>();
            memory
                .checkpoint_session(&stream, "focus", &rows, &[])
                .await?;
            let page = memory.composer_history("focus").await?;
            ensure!(page.limited && page.prompts.len() == MAX_CURRENT + 1);
            ensure!(page.prompts[0].text == format!("prompt {MAX_CURRENT}"));
            ensure!(page.prompts[MAX_CURRENT - 1].text == "prompt 1");
            ensure!(page.prompts[MAX_CURRENT].session_id == "older");
            let removed = memory
                .remove_session("focus", created.lifecycle_generation)
                .await?;
            let page = memory.composer_history("older").await?;
            ensure!(!page.limited && page.prompts.len() == 1);
            ensure!(page.prompts[0].text == "last in another session");
            memory
                .restore_session("focus", removed.lifecycle_generation)
                .await?;
            ensure!(memory.composer_history("older").await?.prompts.len() == rows.len() + 1);
            let more = vec![Message::text(ROLE, "whole prompt"); MAX_ENTRIES];
            memory
                .checkpoint_session(&stream, "focus", &more, &[])
                .await?;
            let page = memory.composer_history("older").await?;
            ensure!(page.limited && page.prompts.len() == MAX_ENTRIES);
            ensure!(page.prompts[0].session_id == "older");
            ensure!(
                page.prompts[1..]
                    .iter()
                    .all(|p| p.session_id == "focus" && p.text == "whole prompt")
            );
            let large = vec![Message::text(ROLE, full.clone()); MAX_BYTES / full.len() + 1];
            memory
                .checkpoint_session(&stream, "focus", &large, &[])
                .await?;
            let page = memory.composer_history("focus").await?;
            ensure!(page.limited && page.prompts.len() == MAX_BYTES / full.len());
            ensure!(page.prompts.iter().all(|item| item.text == full));
            memory
                .append_session_message(&stream, "focus", &Message::text("user", "unrelated"))
                .await?;
            ensure!(memory.composer_history("focus").await.is_err());
            memory.close().await
        })
        .await
    }
}
