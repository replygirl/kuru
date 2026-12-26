use super::*;
use reqwest::multipart::{Form, Part};
use serde_json::json;

const CDN: &str = "https://cdn.discordapp.com";
const MAX_REPLY: usize = 8 * 1024 * 1024;

// Accept a signed attachment, never a user-supplied destination. Preserve
// the query exactly, without sending the API Authorization header.
fn attachment_path(reference: &str) -> Result<&str> {
    let path = reference.strip_prefix(CDN).ok_or(Issue::Invalid)?;
    let file = path.split('?').next().ok_or(Issue::Invalid)?;
    let mut segments = file
        .strip_prefix("/attachments/")
        .ok_or(Issue::Invalid)?
        .split('/');
    for _ in 0..2 {
        let id = segments.next().ok_or(Issue::Invalid)?;
        if !id
            .parse::<u64>()
            .is_ok_and(|v| v != 0 && v.to_string() == id)
        {
            return Err(Issue::Invalid);
        }
    }
    let name = segments.next().ok_or(Issue::Invalid)?;
    let lower = name.to_ascii_lowercase();
    if segments.next().is_some()
        || path.contains(['#', '\\'])
        || name.is_empty()
        || lower.contains("%2f")
        || lower.contains("%5c")
        || matches!(lower.replace("%2e", ".").as_str(), "." | "..")
    {
        return Err(Issue::Invalid);
    }
    Ok(path)
}

impl Discord {
    /// A caller must separately admit the sender and media before this request.
    pub async fn fetch(&self, file: &Attachment, limit: usize) -> Result<Zeroizing<Vec<u8>>> {
        if file.installation() != self.installation() {
            return Err(Issue::Invalid);
        }
        let path = attachment_path(file.reference())?;
        let url = match self.bot.transport.fixture() {
            Some(addr) => format!("http://{addr}{path}"),
            None => format!("{CDN}{path}"),
        };
        let request = self
            .bot
            .client
            .get(url)
            .header(header::USER_AGENT, USER_AGENT);
        http::download(request, file.declared_size, limit).await
    }

    /// One caller-approved WAV file. No source path or original file metadata.
    pub async fn send_audio(&self, address: &Address, bytes: &[u8]) -> SendOutcome {
        if bytes.is_empty() || bytes.len() > MAX_REPLY {
            return SendOutcome::Rejected;
        }
        let Ok(post) = self.post(address) else {
            return SendOutcome::Rejected;
        };
        let (body, upload) = http::Upload::body(bytes);
        let Ok(part) = Part::stream_with_length(body, bytes.len() as u64)
            .file_name("reply.wav")
            .mime_str("audio/wav")
        else {
            return SendOutcome::Rejected;
        };
        let payload = json!({"allowed_mentions":{"parse":[]}, "flags":4,
                              "attachments":[{"id":0,"filename":"reply.wav"}]});
        let form = Form::new()
            .text("payload_json", payload.to_string())
            .part("files[0]", part);
        self.publish(
            address,
            upload
                .send(
                    post.multipart(form),
                    self.bot.transport.fixture().is_none(),
                    ENVELOPE,
                )
                .await,
        )
    }
}
