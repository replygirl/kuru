use super::*;

pub(super) fn identity(user: &Value) -> Result<(String, String, String)> {
    ensure!(user["bot"] == true, "Discord bot identity unavailable");
    let id = snowflake(user, "id")?.to_string();
    Ok((id.clone(), id.clone(), format!("<@{id}>")))
}

pub(crate) fn snowflake(value: &Value, key: &str) -> Result<u64> {
    let raw = field(value, key)?;
    let id = raw
        .parse::<u64>()
        .ok()
        .filter(|id| *id != 0)
        .context("invalid Discord ID")?;
    ensure!(raw == id.to_string(), "noncanonical Discord ID");
    Ok(id)
}

pub(crate) fn human(message: &Value) -> bool {
    matches!(message["type"].as_u64(), Some(0 | 19))
        && message["author"]["bot"] != true
        && message["author"]["system"] != true
        && message["webhook_id"].is_null()
}

pub(super) fn inbound(
    adapter: &Adapter,
    dispatch: &Value,
    channel: Option<&Value>,
) -> Result<Option<Incoming>> {
    if dispatch["op"] != 0 || dispatch["t"] != "MESSAGE_CREATE" {
        return Ok(None);
    }
    let message = &dispatch["d"];
    let author = &message["author"];
    if !human(message) {
        return Ok(None);
    }
    let sender = snowflake(author, "id")?.to_string();
    if sender == adapter.bot {
        return Ok(None);
    }
    let room = snowflake(message, "channel_id")?.to_string();
    let mut text = message["content"].as_str().unwrap_or_default();
    let audience = if message["guild_id"].is_null() {
        let channel = channel.context("Discord private room was not verified")?;
        ensure!(channel["id"] == room, "Discord private room mismatch");
        if channel["type"] != 1
            || !channel["recipients"]
                .as_array()
                .is_some_and(|people| people.len() == 1 && people[0]["id"] == sender)
        {
            return Ok(None);
        }
        Audience::Direct
    } else {
        snowflake(message, "guild_id")?;
        if !message["mentions"]
            .as_array()
            .is_some_and(|people| people.iter().any(|person| person["id"] == adapter.bot))
        {
            return Ok(None);
        }
        let Some(body) = after_mention(text, &adapter.mention)
            .or_else(|| after_mention(text, &format!("<@!{}>", adapter.bot)))
        else {
            return Ok(None);
        };
        text = body;
        Audience::Group
    };
    // A Discord thread has its own channel ID.
    let files = message["attachments"]
        .as_array()
        .context("missing Discord attachment list")?;
    let media = match files.as_slice() {
        [asset] if asset.get("size").is_none_or(Value::is_u64) => {
            file(adapter, asset, "url", "content_type", None).filter(|item| {
                item.reference()
                    .starts_with(&format!("https://cdn.discordapp.com/attachments/{room}/"))
            })
        }
        _ => None,
    };
    let id = snowflake(message, "id")?;
    let sent = 1_420_070_400 + (id >> 22) / 1000;
    let body = text_or_file(text, media, !files.is_empty());
    Ok(Some(adapter.message(
        sender,
        Conversation {
            audience,
            room,
            thread: None,
        },
        id.to_string(),
        sent,
        body,
    )))
}
