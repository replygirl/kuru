//! A small read-only welcome projection. Keep the full picker and private
//! runtime state off the interactive launch path.

use super::{Harness, MemoryStore, Project, SessionLifecycleState, ingress};
use anyhow::Result;
use kuru_core::{ContentBlock, Message, Mode};
use kuru_memory::{PublicTranscriptEntry, PublicTurnRecord};

#[derive(Clone, Debug)]
pub struct RecentConversation {
    pub id: String,
    pub label: String,
    pub mode: Mode,
    pub prompt: Option<String>,
    pub admitted_at_unix_ms: Option<u64>,
}

// Normalize before returning the projection. A multi-megabyte paste must
// never turn into a second transcript in memory or a multi-row control.
fn line(text: &str) -> String {
    let mut chars = text.chars();
    let mut out = String::new();
    let mut space = false;
    for c in chars.by_ref().take(256) {
        if c.is_whitespace()
            || c.is_control()
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        {
            space = !out.is_empty();
        } else {
            if space {
                out.push(' ');
                space = false;
            }
            out.push(c);
        }
    }
    if !out.is_empty() && chars.next().is_some() {
        out.push('…');
    }
    out
}

fn public_text(message: &Message) -> Option<String> {
    if message.role != "user" {
        return None;
    }
    message.blocks.iter().find_map(|block| match block {
        ContentBlock::Text { text } => Some(line(text)).filter(|text| !text.is_empty()),
        _ => None,
    })
}

fn prompt(record: &PublicTurnRecord) -> Option<(Option<String>, Option<u64>)> {
    let user = record.user_entry.as_ref()?;
    Some((public_text(user), record.admitted_at_unix_ms))
}

impl Harness {
    /// Use one read cut and a fixed number of candidate sessions. The full
    /// picker handles older, removed and cross-workspace sessions.
    pub async fn recent_conversations(
        memory: &MemoryStore,
        project: &Project,
        current: &str,
    ) -> Result<Vec<RecentConversation>> {
        memory.ensure_project_scope(&project.scope())?;
        memory
            .with_state_read_cut(async |cut| {
                let catalog = cut
                    .session_catalog_page(Some(SessionLifecycleState::Active), None, 16)
                    .await?;
                let mut rows = Vec::new();
                for row in catalog.records {
                    if row.session_id == current
                        || ingress::reserved_session(&row.session_id)
                        || row.session_id.is_empty()
                        || line(&row.session_id) != row.session_id
                        || row.session_id.chars().any(char::is_whitespace)
                        || (row.head_node_id.is_none()
                            && row.pending_node_id.is_none()
                            && row.legacy_prefix.is_none())
                        || !memory.session_in_workspace(project, &row)?
                    {
                        continue;
                    }
                    // Look past a recent continuation or legacy reply. Never
                    // traverse a long history just to fill an optional preview.
                    let page = cut.public_transcript_page(&row.session_id, None, 3).await?;
                    let (prompt, admitted_at_unix_ms) = page
                        .pending
                        .as_ref()
                        .and_then(prompt)
                        .or_else(|| {
                            page.records.iter().find_map(|entry| match entry {
                                PublicTranscriptEntry::Turn { record } => prompt(record),
                                PublicTranscriptEntry::Legacy { message, .. }
                                    if message.role == "user" =>
                                {
                                    Some((public_text(message), None))
                                }
                                _ => None,
                            })
                        })
                        .unwrap_or_default();
                    rows.push(RecentConversation {
                        id: row.session_id,
                        label: line(&row.label),
                        mode: row.mode,
                        prompt,
                        admitted_at_unix_ms,
                    });
                    if rows.len() == 3 {
                        break;
                    }
                }
                Ok(rows)
            })
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_bounds_plain_public_text_and_ignores_other_blocks() {
        assert_eq!(line("  hello\t\n世\u{1b}界\u{202e}"), "hello 世 界");
        let large = line(&"猫".repeat(4000));
        assert_eq!(large.chars().count(), 257);
        assert!(large.ends_with('…'));
        assert!(public_text(&Message::text("assistant", "other speaker")).is_none());
        let mut mixed = Message::text("user", "  a\npublic message  ");
        mixed.blocks.insert(
            0,
            ContentBlock::ReasoningSummary {
                text: "private".into(),
            },
        );
        assert_eq!(public_text(&mixed).as_deref(), Some("a public message"));
        mixed.blocks.pop();
        assert!(public_text(&mixed).is_none());
    }
}
