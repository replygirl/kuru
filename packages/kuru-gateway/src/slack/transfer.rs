use super::*;
use reqwest::{StatusCode, header};
use serde_json::json;

const FILES: &str = "https://files.slack.com";
const MAX_REPLY: usize = 8 * 1024 * 1024;

fn file_path<'a>(reference: &'a str, prefix: &str) -> Result<(&'a str, &'a str)> {
    let path = reference.strip_prefix(FILES).ok_or(Issue::Invalid)?;
    let resource = path.split('?').next().ok_or(Issue::Invalid)?;
    let rest = resource.strip_prefix(prefix).ok_or(Issue::Invalid)?;
    if reference.len() > 8192
        || !path
            .bytes()
            .all(|b| b.is_ascii_graphic() && !matches!(b, b'#' | b'\\'))
        || rest.split('/').any(|part| {
            let lower = part.to_ascii_lowercase();
            part.is_empty()
                || lower.contains("%2f")
                || lower.contains("%5c")
                || matches!(lower.replace("%2e", ".").as_str(), "." | "..")
        })
    {
        return Err(Issue::Invalid);
    }
    Ok((path, rest))
}

impl Slack {
    fn file_url(&self, path: &str) -> String {
        match self.fixture {
            Some(addr) => format!("http://{addr}{path}"),
            None => format!("{FILES}{path}"),
        }
    }

    /// Download only a checked attachment in this installation's workspace.
    pub async fn fetch(&self, file: &Attachment, limit: usize) -> Result<Zeroizing<Vec<u8>>> {
        if file.installation() != self.installation() {
            return Err(Issue::Invalid);
        }
        let (team, _) = self
            .installation()
            .id
            .split_once('.')
            .ok_or(Issue::Invalid)?;
        let (path, resource) = file_path(file.reference(), "/files-pri/")?;
        let (owner, _) = resource.split_once('/').ok_or(Issue::Invalid)?;
        let (workspace, id) = owner.split_once('-').ok_or(Issue::Invalid)?;
        if workspace != team || !file_id(id) {
            return Err(Issue::Invalid);
        }
        let request = self
            .client
            .get(self.file_url(path))
            .bearer_auth(self.bot.as_str());
        http::download(request, file.declared_size, limit).await
    }

    async fn upload(&self, bytes: &[u8]) -> Result<String> {
        let request = self
            .post("files.getUploadURLExternal")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(format!("filename=reply.wav&length={}", bytes.len()));
        let mut body = checked(http::exchange(request, ENVELOPE).await?)?;
        let url = match body["upload_url"].take() {
            Value::String(value) => Zeroizing::new(value),
            _ => return Err(Issue::Invalid),
        };
        let (path, _) = file_path(&url, "/upload/v1/")?;
        let id = body["file_id"]
            .as_str()
            .filter(|s| file_id(s))
            .ok_or(Issue::Invalid)?;
        // This exact upload URL carries its own ticket. No bot or app token.
        let (body, upload) = http::Upload::body(bytes);
        let request = self
            .client
            .post(self.file_url(path))
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .header(header::CONTENT_LENGTH, bytes.len())
            .body(body);
        let response = upload
            .send(request, self.fixture.is_none(), ENVELOPE)
            .await?;
        if response.status != StatusCode::OK.as_u16() {
            return Err(Issue::Invalid);
        }
        Ok(id.to_owned())
    }

    /// Share only a caller-approved WAV, keeping the original destination.
    pub async fn send_audio(&self, address: &Address, bytes: &[u8]) -> SendOutcome {
        if bytes.is_empty() || bytes.len() > MAX_REPLY || self.destination(address).is_err() {
            return SendOutcome::Rejected;
        }
        let id = match self.upload(bytes).await {
            Ok(id) => id,
            Err(Issue::RateLimited(after)) => return SendOutcome::rate_limited(after),
            Err(_) => return SendOutcome::Rejected,
        };
        let mut body = json!({"files":[{"id":id,"title":"Kuru reply"}],"channel_id":address.conversation.room});
        if let Some(thread) = &address.conversation.thread {
            body["thread_ts"] = json!(thread);
        }
        let request = self.post("files.completeUploadExternal").json(&body);
        let Ok(reply) = http::exchange(request, ENVELOPE).await else {
            return SendOutcome::Uncertain;
        };
        // A gateway failure can hide successful publication. Do not retry
        // on the strength of a contradictory error body.
        if reply.status == 408 || reply.status >= 500 {
            return SendOutcome::Uncertain;
        }
        if reply.status == 429 || reply.body["error"] == "ratelimited" {
            return SendOutcome::rate_limited(crate::wire::retry_delay(
                reply.retry.as_deref(),
                &reply.body,
            ));
        }
        if !(200..300).contains(&reply.status) || reply.body["ok"] == false {
            return SendOutcome::Rejected;
        }
        if reply.body["ok"] == true
            && matches!(reply.body["files"].as_array().map(Vec::as_slice),Some([file]) if file["id"]==id)
        {
            SendOutcome::Sent
        } else {
            SendOutcome::Uncertain
        }
    }
}

fn file_id(value: &str) -> bool {
    value.starts_with('F')
        && (2..=128).contains(&value.len())
        && value.bytes().all(|b| b.is_ascii_alphanumeric())
}
