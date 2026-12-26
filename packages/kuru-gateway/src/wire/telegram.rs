use super::*;

pub(super) fn identity(value: &Value) -> Result<(String, String, String)> {
    let me = &value["result"];
    ensure!(
        value["ok"] == true && me["is_bot"] == true,
        "Telegram bot identity unavailable"
    );
    let id = positive(me, "id")?.to_string();
    let handle = field(me, "username")?;
    identifier(handle)?;
    Ok((id.clone(), id, format!("@{handle}")))
}

fn positive(value: &Value, key: &str) -> Result<u64> {
    value[key]
        .as_u64()
        .filter(|id| *id > 0)
        .context("invalid Telegram identifier")
}

pub(super) fn inbound(adapter: &Adapter, update: &Value) -> Result<Option<Incoming>> {
    let Some(message) = update.get("message") else {
        return Ok(None);
    };
    let from = &message["from"];
    if from["is_bot"] != false || !message["sender_chat"].is_null() || !message["via_bot"].is_null()
    {
        return Ok(None);
    }
    let sender = positive(from, "id")?.to_string();
    if sender == adapter.bot {
        return Ok(None);
    }
    let chat = &message["chat"];
    let room = chat["id"]
        .as_i64()
        .filter(|id| *id != 0)
        .context("invalid Telegram conversation")?
        .to_string();
    let mut text = message["text"]
        .as_str()
        .or_else(|| message["caption"].as_str())
        .unwrap_or_default();
    let audience = match field(chat, "type")? {
        "private" if sender == room => Audience::Direct,
        "group" | "supergroup" => {
            let Some(body) = addressed(text, &adapter.mention) else {
                return Ok(None);
            };
            text = body;
            Audience::Group
        }
        _ => return Ok(None),
    };
    // Telegram also numbers ordinary reply chains, but only a topic can be
    // the destination of a reply. A chain belongs to its whole room.
    let thread = match message.get("is_topic_message") {
        Some(Value::Bool(true)) => Some(positive(message, "message_thread_id")?.to_string()),
        None | Some(Value::Bool(false)) => None,
        Some(_) => anyhow::bail!("invalid Telegram topic indicator"),
    };
    let photo = message["photo"].as_array().and_then(|sizes| sizes.last());
    let media = if let Some(photo) = photo {
        file(
            adapter,
            photo,
            "file_id",
            "mime_type",
            Some(MediaKind::Image),
        )
    } else if let Some(voice) = message.get("voice") {
        file(
            adapter,
            voice,
            "file_id",
            "mime_type",
            Some(MediaKind::Voice),
        )
    } else {
        let document = message.get("audio").unwrap_or(&message["document"]);
        file(adapter, document, "file_id", "mime_type", None)
    };
    let body = text_or_file(text, media, message.get("text").is_none());
    Ok(Some(adapter.message(
        sender,
        Conversation {
            audience,
            room,
            thread,
        },
        positive(message, "message_id")?.to_string(),
        positive(message, "date")?,
        body,
    )))
}

fn addressed<'a>(text: &'a str, mention: &str) -> Option<&'a str> {
    // Telegram's default group privacy filter forwards explicit bot
    // commands. No group needs to give this bot access to all messages.
    let text = text.trim_start();
    let text = text.strip_prefix("/ask").unwrap_or(text);
    let (head, tail) = text.split_at_checked(mention.len())?;
    // A longer username can begin with this one.
    let continues = tail.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
    if !head.eq_ignore_ascii_case(mention) || continues {
        return None;
    }
    after_mention(text, head)
}
