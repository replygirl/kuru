use super::{ENVELOPE, Issue, Result, Telegram, http};
use crate::{Address, Attachment, SendOutcome, wire};
use reqwest::multipart::{Form, Part};
use serde_json::json;
use zeroize::Zeroizing;

// Bot API getFile limit. Callers may supply a smaller decode ceiling.
const MAX_DOWNLOAD: usize = 20 * 1024 * 1024;
const MAX_REPLY: usize = 8 * 1024 * 1024;

impl Telegram {
    /// Fetch only after the caller has authorized the sender and media.
    pub async fn fetch(&self, file: &Attachment, limit: usize) -> Result<Zeroizing<Vec<u8>>> {
        let limit = limit.min(MAX_DOWNLOAD);
        let id = file.reference();
        if file.installation() != self.installation()
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        {
            return Err(Issue::Invalid);
        }
        if limit == 0 {
            return Err(Issue::TooLarge);
        }
        let info = self
            .bot
            .read("getFile", &json!({"file_id":id}), ENVELOPE)
            .await?;
        let metadata = &info["result"];
        // The download handle can change while the file identity stays fixed.
        if metadata["file_id"].as_str().is_none_or(|value| {
            value.is_empty() || value.len() > 4096 || !value.bytes().all(|b| b.is_ascii_graphic())
        }) || file
            .telegram_unique
            .as_deref()
            .is_none_or(|unique| metadata["file_unique_id"] != unique)
        {
            return Err(Issue::Invalid);
        }
        let expected = metadata
            .get("file_size")
            .map(|n| n.as_u64().ok_or(Issue::Invalid))
            .transpose()?;
        if expected.is_some_and(|n| n > limit as u64) {
            return Err(Issue::TooLarge);
        }
        let path = metadata["file_path"]
            .as_str()
            .filter(|s| safe_path(s))
            .ok_or(Issue::Invalid)?;
        let response = self
            .bot
            .client
            .get(format!(
                "{}/file/bot{}/{path}",
                self.bot.origin,
                self.bot.token.as_str()
            ))
            .send()
            .await
            .map_err(|_| Issue::Unavailable)?;
        if response.status() != reqwest::StatusCode::OK {
            return Err(Issue::Unavailable);
        }
        if response
            .headers()
            .contains_key(reqwest::header::CONTENT_RANGE)
        {
            return Err(Issue::Invalid);
        }
        let bytes = http::bytes(response, limit).await?;
        if bytes.is_empty() || expected.is_some_and(|n| n != bytes.len() as u64) {
            return Err(Issue::Invalid);
        }
        Ok(bytes)
    }

    /// Only the calling voice service decides whether to send audio. Keep
    /// the file name fixed and avoid any path, caption or other metadata.
    pub async fn send_audio(&self, address: &Address, bytes: &[u8]) -> SendOutcome {
        if &address.installation != self.installation()
            || bytes.is_empty()
            || bytes.len() > MAX_REPLY
        {
            return SendOutcome::Rejected;
        }
        let Ok((room, thread)) = wire::telegram_destination(address) else {
            return SendOutcome::Rejected;
        };
        let (body, upload) = http::Upload::body(bytes);
        let Ok(document) = Part::stream_with_length(body, bytes.len() as u64)
            .file_name("reply.wav")
            .mime_str("audio/wav")
        else {
            return SendOutcome::Rejected;
        };
        let mut form = Form::new()
            .text("chat_id", room.to_string())
            .part("document", document);
        if let Some(id) = thread {
            form = form.text("message_thread_id", id.to_string());
        }
        let request = self.bot.post("sendDocument").multipart(form);
        self.publish(
            address,
            upload
                .send(request, self.bot.origin == super::API, ENVELOPE)
                .await,
        )
    }
}

fn safe_path(path: &str) -> bool {
    path.len() <= 1024
        && path.split('/').all(|piece| {
            !matches!(piece, "" | "." | "..")
                && piece
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
        })
}
