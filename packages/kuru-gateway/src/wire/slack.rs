use super::*;

pub(super) fn identity(auth: &Value) -> Result<(String, String, String)> {
    ensure!(auth["ok"] == true, "Slack bot identity unavailable");
    let team = field(auth, "team_id")?;
    let bot = field(auth, "user_id")?;
    let _ = field(auth, "bot_id")?;
    ensure!(
        [team, bot]
            .iter()
            .all(|id| id.bytes().all(|b| b.is_ascii_alphanumeric())),
        "invalid Slack workspace or bot account"
    );
    Ok((format!("{team}.{bot}"), bot.to_owned(), format!("<@{bot}>")))
}

pub(crate) fn room(audience: Audience, room: &str) -> bool {
    // Slack accepts user IDs as aliases which can open a new DM.
    matches!(
        (audience, room.as_bytes().first()),
        (Audience::Direct, Some(b'D')) | (Audience::Group, Some(b'C' | b'G'))
    ) && room.len() > 1
        && room.bytes().all(|b| b.is_ascii_alphanumeric())
}

pub(super) fn inbound(adapter: &Adapter, envelope: &Value) -> Result<Option<Incoming>> {
    if envelope["type"] != "events_api" {
        return Ok(None);
    }
    let payload = &envelope["payload"];
    if payload["type"] != "event_callback" {
        return Ok(None);
    }
    // App-level Socket Mode connections can receive events for multiple
    // installations. Never use a bot token for a different team.
    let Some(team) = payload["team_id"].as_str() else {
        return Ok(None);
    };
    if adapter
        .installation
        .id
        .strip_suffix(&format!(".{}", adapter.bot))
        != Some(team)
    {
        return Ok(None);
    }
    if !payload["authorizations"]
        .as_array()
        .is_some_and(|installs| {
            installs.iter().any(|install| {
                install["is_bot"] == true
                    && install["user_id"] == adapter.bot
                    && install["team_id"] == team
            })
        })
    {
        return Ok(None);
    }
    let message = &payload["event"];
    if !message["bot_id"].is_null()
        || !message["bot_profile"].is_null()
        || message["hidden"] == true
        || (!message["subtype"].is_null() && message["subtype"] != "file_share")
    {
        return Ok(None);
    }
    let mut text = message["text"].as_str().unwrap_or_default();
    let audience = match field(message, "type")? {
        "message" if message["channel_type"] == "im" => Audience::Direct,
        "app_mention" => {
            let Some(body) = after_mention(text, &adapter.mention) else {
                return Ok(None);
            };
            text = body;
            Audience::Group
        }
        _ => return Ok(None),
    };
    let sender = field(message, "user")?;
    if sender == adapter.bot {
        return Ok(None);
    }
    let room = field(message, "channel")?;
    if !self::room(audience, room) {
        return Ok(None);
    }
    let stamp = field(message, "ts")?;
    let sent = timestamp(stamp)?;
    let thread = message
        .get("thread_ts")
        .map(|_| field(message, "thread_ts").and_then(|id| timestamp(id).map(|_| id.to_owned())))
        .transpose()?;
    let files = match &message["files"] {
        Value::Null => &[][..],
        Value::Array(files) => files.as_slice(),
        _ => anyhow::bail!("invalid Slack attachment list"),
    };
    let media = match files {
        // Non-editable files can have only the authenticated content URL.
        [asset] if asset.get("url_private_download").is_none() => {
            file(adapter, asset, "url_private", "mimetype", None)
        }
        [asset] => file(adapter, asset, "url_private_download", "mimetype", None),
        _ => None,
    };
    let text = text
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&");
    let body = text_or_file(
        &text,
        media,
        !files.is_empty() || message["subtype"] == "file_share",
    );
    Ok(Some(adapter.message(
        sender.into(),
        Conversation {
            audience,
            room: room.into(),
            thread,
        },
        field(payload, "event_id")?.into(),
        sent,
        body,
    )))
}

pub(crate) fn timestamp(value: &str) -> Result<u64> {
    let (seconds, fraction) = value.split_once('.').context("missing Slack timestamp")?;
    ensure!(
        !fraction.is_empty()
            && fraction.bytes().all(|c| c.is_ascii_digit())
            && seconds.bytes().all(|c| c.is_ascii_digit()),
        "invalid Slack timestamp"
    );
    seconds.parse().context("invalid Slack event time")
}
