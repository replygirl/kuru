//! Transcription belongs to the bound subscription session. It cannot be
//! requested with an API key or a login still awaiting project approval.
use super::{Provider, SubscriptionSession};
use crate::{
    providers::{
        SendPolicy,
        diagnostics::{self, Operation},
        same_session,
    },
    retry::OperationBudget,
    speech,
};
use anyhow::{Context, Result, ensure};
use std::time::Duration;
use tokio::{sync::watch, time::Instant};
use uuid::Uuid;

impl SubscriptionSession {
    /// Pass the binding observed before recording. Replacing or removing
    /// the session invalidates the clip, even if the new login also works.
    /// A dropped future stops further network work and discards the draft.
    pub async fn transcribe(&self, binding: [u8; 32], samples: &[i16]) -> Result<String> {
        let provider = self.active().await?;
        ensure!(
            provider.login_binding() == Some(binding),
            "ChatGPT login changed. Record again or type a message"
        );
        let base = provider
            .base
            .strip_suffix("/codex")
            .context("ChatGPT dictation unavailable. Type a message")?;
        let clip = speech::wav(samples)?;
        let boundary = Uuid::new_v4();
        let mut bytes = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        ).into_bytes();
        bytes.reserve(clip.len() + 48);
        bytes.extend_from_slice(&clip);
        drop(clip);
        bytes.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let request = provider
            .client
            .post(format!("{base}/transcribe"))
            .header(
                reqwest::header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(bytes);

        let operation = Operation::ChatgptDictation;
        let response = provider
            .send(request, operation, &OperationBudget::new(), None, None)
            .await
            .map_err(|_| {
                anyhow::anyhow!("ChatGPT dictation failed. Check your sign-in or type a message")
            })?;
        let transcript = diagnostics::transcript(response).await.map_err(|_| {
            anyhow::anyhow!("No usable ChatGPT transcript. Record again or type a message")
        })?;
        // The session guard protects this client, but another process can
        // replace the local login while the service returns its answer.
        provider.check_local_identity().await.map_err(|_| {
            anyhow::anyhow!("ChatGPT login changed. Record again or type a message")
        })?;
        speech::checked_transcript(&transcript, samples.len())
    }
}

impl SendPolicy<'_> {
    /// Keep the multipart template replayable. Only the current attempt owns
    /// a streaming body, and every attempt checks the clip's login again.
    pub(in crate::providers) async fn upload_dictation(
        &self,
        builder: reqwest::RequestBuilder,
    ) -> Result<reqwest::Result<reqwest::Response>> {
        let (client, request) = builder.build_split();
        let mut request = request?;
        let body = request.body_mut().take().context("missing recording")?;
        let size = body.as_bytes().context("missing recording")?.len();
        request
            .headers_mut()
            .insert(reqwest::header::CONTENT_LENGTH, size.into());
        let (manager, initial) = self
            .subscription
            .context("dictation requires a subscription")?;
        same_session(initial, &manager.credentials_snapshot().await?)?;
        let (progress, latest) = watch::channel(Instant::now());
        *request.body_mut() = Some(reqwest::Body::wrap_stream(upload(body, size, progress)));
        while_progressing(client.execute(request), latest, self.start_timeout).await
    }
}

// A transport read advances the upload. Neither wake-ups nor a pending
// response count. Keep a single timestamp and copy only the requested piece.
const PIECE: usize = 64 * 1024;

fn upload(
    body: reqwest::Body,
    size: usize,
    progress: watch::Sender<Instant>,
) -> impl futures::Stream<Item = Result<Vec<u8>>> {
    futures::stream::iter((0..size).step_by(PIECE).map(move |start| {
        let part = body
            .as_bytes()
            .and_then(|bytes| bytes.get(start..(start + PIECE).min(size)))
            .context("invalid audio upload")?;
        progress.send_replace(Instant::now());
        Ok(part.to_vec())
    }))
}

async fn while_progressing<F: Future>(
    pending: F,
    latest: watch::Receiver<Instant>,
    silence: Duration,
) -> Result<F::Output> {
    tokio::pin!(pending);
    loop {
        let last = *latest.borrow();
        let result = tokio::time::timeout_at(last + silence, &mut pending).await;
        if result.is_ok() || *latest.borrow() == last {
            return result.context("dictation upload or response headers stalled");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::StreamExt;

    #[tokio::test(start_paused = true)]
    async fn dictation_only_renews_on_consumed_upload_pieces() {
        let silence = crate::providers::COMPLETION_TIMEOUT;
        for stall in [false, true] {
            let recording = vec![1; PIECE * 2 + 7];
            let (progress, latest) = watch::channel(Instant::now());
            let mut stream = upload(
                reqwest::Body::from(recording.clone()),
                recording.len(),
                progress,
            );
            let mut received = Vec::new();
            let receiver = async {
                for _ in 0..3 {
                    tokio::time::sleep(silence * 3 / 4).await;
                    received.extend(stream.next().await.unwrap().unwrap());
                    if stall {
                        tokio::time::sleep(silence + Duration::from_secs(1)).await;
                    }
                }
                assert!(stream.next().await.is_none());
            };
            let outcome = while_progressing(receiver, latest, silence).await;
            if stall {
                assert!(outcome.is_err());
                assert_eq!(received, recording[..PIECE]);
            } else {
                outcome.unwrap();
                assert_eq!(received, recording);
            }
        }
    }
}
