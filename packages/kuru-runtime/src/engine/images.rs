//! Prepared attachments travel only with admitted user input. The turn
//! journal binds their exact order without storing another copy.
use super::*;
use kuru_connectors::images::Attachments;
use kuru_core::ContentBlock;

#[cfg(test)]
mod tests;

impl TurnOrigin<'_> {
    pub(super) async fn images(self) -> Result<(Vec<ContentBlock>, Option<String>)> {
        match self {
            Self::Images(attachments)
            | Self::Checked(attachments, _)
            | Self::Channel {
                images: Some(attachments),
                ..
            } => {
                let images = blocks(attachments);
                let binding = digest(&images).await?;
                Ok((images, binding))
            }
            Self::Retry(submission) => Ok((Vec::new(), submission.image_digest.clone())),
            _ => Ok((Vec::new(), None)),
        }
    }
}

pub(super) fn blocks(attachments: &Attachments) -> Vec<ContentBlock> {
    attachments
        .items()
        .iter()
        .map(|item| item.block())
        .collect()
}

pub(super) fn entry(prompt: &str, images: &[ContentBlock]) -> Message {
    let mut entry = user(prompt);
    entry.blocks.extend_from_slice(images);
    entry
}

pub(super) async fn digest(images: &[ContentBlock]) -> Result<Option<String>> {
    if images.is_empty() {
        return Ok(None);
    }
    let images = images.to_vec();
    tokio::task::spawn_blocking(move || {
        let mut digest = Sha256::new();
        digest.update(b"kuru.local-images.v1\0");
        for block in images {
            let ContentBlock::Image {
                media_type,
                data_base64,
            } = block
            else {
                bail!("invalid attachment in admitted user entry")
            };
            ensure!(media_type == "image/png", "invalid admitted image type");
            let bytes = data_base64.as_str().as_bytes();
            digest.update((bytes.len() as u64).to_be_bytes());
            digest.update(bytes);
        }
        Ok(Some(
            digest
                .finalize()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
        ))
    })
    .await
    .context("verify admitted images")?
}

impl Harness {
    /// Check the necessarily selected pixels against a known common model.
    /// This is local sizing only. Text rewrites, phase-specific models and
    /// final retained context are checked again on the actual actor request.
    pub(super) async fn check_new_images(
        &self,
        target: Option<&str>,
        images: &[ContentBlock],
    ) -> Result<()> {
        let choices = if let Some(id) = target {
            vec![self.part_model(id)?]
        } else {
            self.part_models()?
        };
        let Some(first) = choices.first() else {
            return Ok(());
        };
        if choices.iter().any(|part| {
            part.provider != self.config.provider || part.choice.model != first.choice.model
        }) {
            return Ok(());
        }
        let model = &first.choice.model;
        let metadata =
            self.resolved_metadata(model, self.model_infos.get().map_or(&[], Vec::as_slice))?;
        let budget = ContextBudget::resolve(
            metadata.resolved_context_window(self.config.assumed_context_window_tokens),
            metadata.max_output_tokens.as_ref().map(|fact| fact.value),
            self.config.context_output_reserve_tokens,
        )?;
        let request = kuru_core::CompletionRequest {
            actor: "local-image-admission".to_owned(),
            model: model.clone(),
            effort: None,
            instructions: String::new(),
            shared_instruction_prefix_bytes: None,
            messages: vec![Message {
                role: "user".to_owned(),
                blocks: images.to_vec(),
            }],
            current_message_count: Some(1),
            response_schema: None,
            context_budget: Some(budget),
            tools: Vec::new(),
        };
        kuru_connectors::measure_provider_context(self.provider.as_ref(), &request)
            .await?
            .ensure_fits()?;
        Ok(())
    }

    /// Whether this session has a record of the turn. Without one, nothing of
    /// it was stored or sent, and only the caller still has its images.
    pub async fn turn_recorded(&self, turn_id: &str) -> Result<bool> {
        let key = self.turn_journal_key(turn_id);
        Ok(self.memory.get(&key).await?.is_some())
    }

    /// Only one-shot Run can supply an output constraint. Interactive
    /// callers keep the same local admission path without a schema.
    pub async fn run_headless(
        &mut self,
        prompt: &str,
        turn_id: &str,
        attachments: &Attachments,
        schema: Option<&crate::AnswerSchema>,
        cancellation: &CancellationToken,
    ) -> Result<ControlledTurnOutput> {
        let Some(schema) = schema else {
            return self
                .run_local_with_images(prompt, None, turn_id, attachments, cancellation)
                .await;
        };
        self.run_controlled_inner(
            prompt,
            None,
            turn_id,
            TurnOrigin::Checked(attachments, schema),
            cancellation,
            TurnReviewChannels::default(),
        )
        .await
    }

    /// Explicitly supplied pixels bind a local turn just like its text.
    pub async fn run_local_with_images(
        &mut self,
        prompt: &str,
        target: Option<&str>,
        turn_id: &str,
        attachments: &Attachments,
        cancellation: &CancellationToken,
    ) -> Result<ControlledTurnOutput> {
        self.run_controlled_inner(
            prompt,
            target,
            turn_id,
            if attachments.items().is_empty() {
                TurnOrigin::Local
            } else {
                TurnOrigin::Images(attachments)
            },
            cancellation,
            TurnReviewChannels::default(),
        )
        .await
    }

    /// An older safe retry can follow a newer settled turn. Follow the
    /// checked public lineage, never a raw SQL sequence or a source path.
    pub(super) async fn retry_images(
        &self,
        journal: &TurnJournal,
        expected: &str,
        cancellation: &CancellationToken,
    ) -> Result<Vec<ContentBlock>> {
        let session = &self.session.id;
        let node = public_turn_node_id(session, &journal.id)?;
        let mut cursor = None;
        loop {
            cancellation.check()?;
            let page = self
                .memory
                .public_transcript_page(session, cursor.as_ref(), 16)
                .await?;
            let records = page.records.into_iter().filter_map(|entry| match entry {
                PublicTranscriptEntry::Turn { record } => Some(record),
                PublicTranscriptEntry::Legacy { .. } => None,
            });
            if let Some(record) = page
                .pending
                .into_iter()
                .chain(records)
                .find(|r| r.node_id == node)
            {
                ensure!(
                    record.origin_session_id == *session
                        && record.turn_id == journal.id
                        && record.kind == kuru_memory::PublicTurnKind::Primary,
                    "stored attachment turn changed"
                );
                let user = record.user_entry.context("missing admitted images")?;
                let [ContentBlock::Text { text }, images @ ..] = user.blocks.as_slice() else {
                    bail!("invalid admitted image entry");
                };
                ensure!(
                    user.role == "user"
                        && *text == journal.prompt
                        && digest(images).await?.as_deref() == Some(expected),
                    "admitted images no longer match the retry"
                );
                return Ok(images.to_vec());
            }
            cursor = Some(
                page.next
                    .context("admitted image turn not found in this session")?,
            );
        }
    }
}
