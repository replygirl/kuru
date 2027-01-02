//! Protocol payloads shared by the live clients and isolated adapter tests.
//! No configured workspace, real account or credential is used.
use anyhow::{Context, Result, ensure};
use kuru_gateway::{
    Access, Adapter, Audience, Body, Book, Channel, Decision, DeliveryWindow, Event, Group,
    Incoming, MediaKind, SendOutcome, Workspace,
};
use serde_json::{Value, json};
use std::time::Duration;
use uuid::Uuid;

const CHANNELS: [Channel; 3] = [Channel::Telegram, Channel::Discord, Channel::Slack];
const NOW: u64 = 1_800_000_000;

#[test]
fn invalid_accounts_are_rejected_before_connecting_or_sending() {
    use futures::FutureExt;
    use kuru_gateway::{ConnectionIssue, Gateway};
    use zeroize::Zeroizing;

    // Neither route may wait for a socket or require an async runtime to
    // reject malformed credentials. Poll once without a network driver.
    for channel in CHANNELS {
        let invalid = match channel {
            Channel::Telegram => "17:synthetic?query",
            Channel::Discord => "synthetic.bot.data\r\nextra",
            Channel::Slack => "xoxb-synthetic\nxapp-synthetic\nextra",
        };
        let token = Zeroizing::new(invalid.to_owned());
        assert!(matches!(
            Gateway::connect(channel, token.clone()).now_or_never(),
            Some(Err(ConnectionIssue::Credentials))
        ));
        assert!(matches!(
            Gateway::sender(channel, token).now_or_never(),
            Some(Err(ConnectionIssue::Credentials))
        ));
    }
}

fn bot(channel: Channel) -> Result<Adapter> {
    Adapter::identify(
        channel,
        &match channel {
            Channel::Telegram => {
                json!({"ok":true,"result":{"id":123,"is_bot":true,"username":"KuruBot"}})
            }
            Channel::Discord => json!({"id":"123","bot":true}),
            Channel::Slack => json!({"ok":true,"team_id":"T1","user_id":"U123","bot_id":"B2"}),
        },
    )
}

fn message(channel: Channel, group: bool) -> Value {
    match channel {
        Channel::Telegram => json!({"update_id":1,"message":{
           "message_id":77,"date":NOW,"from":{"id":88,"is_bot":false},
           "chat":if group {json!({"id":-5,"type":"supergroup"})} else {json!({"id":88,"type":"private"})},
           "text":if group {"@kurubot: hello"}else{"hello"}
        }}),
        Channel::Discord => json!({"op":0,"t":"MESSAGE_CREATE","s":19,"d":{
            "id":(((NOW-1_420_070_400)*1000)<<22).to_string(),"channel_id":"50",
            "type":0,"author":{"id":"88","username":"ignored"},
            "guild_id":group.then_some("1"), "mentions":[{"id":"123"}],"attachments":[],
            "content":if group {"<@123> hello"}else{"hello"}
        }}),
        Channel::Slack => json!({"type":"events_api","envelope_id":"outer","payload":{
            "event_id":"Ev77","team_id":"T1","type":"event_callback",
            "authorizations":[{"is_bot":true,"team_id":"T1","user_id":"U123"}],
            "event":{"type":if group {"app_mention"}else{"message"},
              "channel_type":if group {"channel"}else{"im"},
              "channel":if group {"C50"}else{"D50"},
              "user":"U88","ts":format!("{NOW}.000001"),
              "text":if group {"<@U123> hello"}else{"hello"}
            }
        }}),
    }
}

fn receive(bot: &Adapter, frame: &Value) -> Result<Option<Incoming>> {
    let verified = json!({"id":"50","type":1,"recipients":[{"id":"88"}]});
    bot.decode(match bot.installation().channel {
        Channel::Telegram => Event::Telegram(frame),
        Channel::Discord => Event::Discord {
            dispatch: frame,
            private_channel: Some(&verified),
        },
        Channel::Slack => Event::Slack(frame),
    })
}

fn required(bot: &Adapter, frame: &Value) -> Result<Incoming> {
    receive(bot, frame)?.context("expected an addressed message")
}

#[test]
fn three_platforms_share_a_closed_gate_notice_and_delivery_identity() -> Result<()> {
    for channel in CHANNELS {
        let adapter = bot(channel)?;
        let direct = message(channel, false);
        let group = message(channel, true);
        let dm = required(&adapter, &direct)?;
        let room = required(&adapter, &group)?;
        ensure!(dm.sent == NOW && room.sent == NOW);
        ensure!(
            dm.address.conversation.audience == Audience::Direct
                && room.address.conversation.audience == Audience::Group
        );
        ensure!(dm.address.sender == room.address.sender);
        ensure!(matches!(dm.body,Body::Text(ref text) if text=="hello"));
        ensure!(matches!(room.body,Body::Text(ref text) if text=="hello"));
        let mut book = Book::empty();
        ensure!(matches!(
            book.receive(&room.address, true, Uuid::new_v4(), NOW, NOW)?,
            Decision::Ignore
        ));
        let Decision::Invite(code) =
            book.receive(&dm.address, true, Uuid::new_v4(), NOW - 3, NOW - 3)?
        else {
            anyhow::bail!("missing invitation")
        };
        let project = Workspace {
            root: std::env::temp_dir().join("fixture"),
            identity: [4; 24],
            scope: format!("project/{}", "5".repeat(64)),
        };
        book.pair(code, NOW - 2, project, Access::default())?;
        book.enable(Group {
            installation: room.address.installation.clone(),
            room: room.address.conversation.room.clone(),
            enabled_at: NOW - 1,
        })?;
        let Decision::Inform(disclosure) =
            book.receive(&room.address, true, Uuid::new_v4(), room.sent, NOW + 2)?
        else {
            anyhow::bail!("missing disclosure")
        };
        ensure!(disclosure.address().notice().contains("Other members"));
        let pending = book.acknowledge(&disclosure)?;
        let target = book.record_fresh(&pending, Uuid::new_v4())?;
        let event = Uuid::new_v5(&Uuid::NAMESPACE_URL, room.id.as_bytes());
        let mut recent = DeliveryWindow::empty();
        ensure!(recent.reserve(&book, &target, event, room.sent, NOW + 3)?);
        let mut again = group.clone();
        match channel {
            Channel::Telegram => again["message"]["text"] = json!("@KuruBot other sender says so"),
            Channel::Discord => again["d"]["content"] = json!("<@!123> other"),
            Channel::Slack => {
                again["envelope_id"] = json!("different");
                again["payload"]["event"]["text"] = json!("<@U123> other");
            }
        }
        let second = required(&adapter, &again)?;
        ensure!(room.id == second.id && room.address == second.address && room.sent == second.sent);
        ensure!(!recent.reserve(&book, &target, event, second.sent, NOW + 4)?);
        let mut unrelated = group.clone();
        match channel {
            Channel::Telegram => unrelated["message"]["text"] = json!("@KuruBot2"),
            Channel::Discord => unrelated["d"]["mentions"] = json!([]),
            Channel::Slack => unrelated["payload"]["event"]["text"] = json!("<@U1234>"),
        }
        ensure!(receive(&adapter, &unrelated)?.is_none());
        let mut automated = direct.clone();
        match channel {
            Channel::Telegram => automated["message"]["from"]["is_bot"] = json!(true),
            Channel::Discord => automated["d"]["webhook_id"] = json!("1"),
            Channel::Slack => automated["payload"]["event"]["bot_id"] = json!("other"),
        }
        ensure!(receive(&adapter, &automated)?.is_none());
    }
    Ok(())
}

#[test]
fn direct_rooms_require_verified_private_message_coordinates() -> Result<()> {
    for channel in CHANNELS {
        ensure!(Adapter::identify(channel, &json!({})).is_err());
    }
    let telegram = bot(Channel::Telegram)?;
    let discord = bot(Channel::Discord)?;
    let slack = bot(Channel::Slack)?;
    let dm = message(Channel::Discord, false);
    ensure!(discord.decode(Event::Telegram(&dm)).is_err());
    ensure!(
        discord
            .decode(Event::Discord {
                dispatch: &dm,
                private_channel: None
            })
            .is_err()
    );
    let multi = json!({"id":"50","type":3,"recipients":[{"id":"88"},{"id":"90"}]});
    ensure!(
        discord
            .decode(Event::Discord {
                dispatch: &dm,
                private_channel: Some(&multi)
            })?
            .is_none()
    );
    let mut other = message(Channel::Slack, false);
    other["payload"]["team_id"] = json!("T2");
    ensure!(receive(&slack, &other)?.is_none());
    let mut other = message(Channel::Slack, false);
    other["payload"]["authorizations"][0]["user_id"] = json!("U0");
    ensure!(receive(&slack, &other)?.is_none());
    let mut other = message(Channel::Slack, false);
    other["payload"]["event"]["channel_type"] = json!("mpim");
    ensure!(receive(&slack, &other)?.is_none());
    let mut user = message(Channel::Telegram, false);
    user["message"]["chat"]["id"] = json!(89);
    ensure!(receive(&telegram, &user)?.is_none());
    ensure!(receive(&telegram, &json!({"edited_message":{}}))?.is_none());

    let mut group = message(Channel::Telegram, true);
    group["message"]["text"] = json!("/ask@KuruBot /new literal text");
    ensure!(
        matches!(required(&telegram, &group)?.body, Body::Text(text) if text == "/new literal text")
    );
    for wrong in ["/ask@OtherBot text", "/ask@KuruBot2 text", "/ask text"] {
        group["message"]["text"] = json!(wrong);
        ensure!(receive(&telegram, &group)?.is_none());
    }
    Ok(())
}

#[test]
fn punctuation_after_a_mention_does_not_hide_the_message() -> Result<()> {
    for (channel, mentions) in [
        (Channel::Telegram, &["@KuruBot", "/ask@kurubot"][..]),
        (Channel::Discord, &["<@123>", "<@!123>"]),
        (Channel::Slack, &["<@U123>"]),
    ] {
        let adapter = bot(channel)?;
        for mention in mentions {
            for (written, expected) in [
                (", hello", "hello"),
                (": hello", "hello"),
                (" , hello", "hello"),
                (",hello, again", "hello, again"),
                (" hello", "hello"),
                ("? hello", "? hello"),
            ] {
                let mut frame = message(channel, true);
                let text = json!(format!("{mention}{written}"));
                match channel {
                    Channel::Telegram => frame["message"]["text"] = text,
                    Channel::Discord => frame["d"]["content"] = text,
                    Channel::Slack => frame["payload"]["event"]["text"] = text,
                }
                let Body::Text(found) = required(&adapter, &frame)?.body else {
                    anyhow::bail!("expected text after {mention}{written}")
                };
                ensure!(found == expected, "{mention}{written} became {found}");
            }
        }
    }
    let telegram = bot(Channel::Telegram)?;
    for other in [
        "@KuruBot2, hello",
        "@KuruBot_test: hello",
        "/ask@KuruBots hello",
    ] {
        let mut frame = message(Channel::Telegram, true);
        frame["message"]["text"] = json!(other);
        ensure!(receive(&telegram, &frame)?.is_none());
    }
    Ok(())
}

#[test]
fn attachment_references_require_separate_authorization_and_unrecognized_kinds_do_not_become_text()
-> Result<()> {
    for channel in CHANNELS {
        let adapter = bot(channel)?;
        for kind in [Some(MediaKind::Image), Some(MediaKind::Voice), None] {
            let mut data = message(channel, false);
            let mime = match kind {
                Some(MediaKind::Image) => "image/png",
                Some(MediaKind::Voice) => "audio/ogg; codecs=opus",
                None => "text/plain",
            };
            match channel {
                Channel::Telegram => {
                    let m = &mut data["message"];
                    m.as_object_mut().unwrap().remove("text");
                    m["caption"] = json!("hello");
                    match kind {
                        Some(MediaKind::Image) => {
                            m["photo"] = json!([{"file_id":"small","file_unique_id":"unique-small"},{"file_id":"largest","file_unique_id":"unique-largest"}])
                        }
                        Some(MediaKind::Voice) => {
                            m["voice"] =
                                json!({"file_id":"largest","file_unique_id":"unique-largest"})
                        }
                        None => {
                            m["document"] = json!({"file_id":"unknown","file_unique_id":"unique-unknown","mime_type":mime})
                        }
                    }
                }
                Channel::Discord => {
                    data["d"]["attachments"] = json!([{"url":"https://cdn.discordapp.com/attachments/50/2/largest","content_type":mime}])
                }
                Channel::Slack => {
                    data["payload"]["event"]["subtype"] = json!("file_share");
                    data["payload"]["event"]["files"] = json!([{"url_private_download":"https://files.slack.com/files-pri/X/largest","mimetype":mime}]);
                }
            }
            match (kind, required(&adapter, &data)?.body) {
                (Some(expected), Body::Attachment { caption, file }) => ensure!(
                    file.kind() == expected
                        && file.mime_hint()
                            == match (channel, expected) {
                                (Channel::Telegram, _) => None,
                                (_, MediaKind::Image) => Some("image/png"),
                                (_, MediaKind::Voice) => Some("audio/ogg"),
                            }
                        && file.reference().ends_with("largest")
                        && caption == "hello"
                ),
                (None, Body::Unsupported) => {}
                _ => anyhow::bail!("unexpected attachment"),
            }
        }
    }
    Ok(())
}

#[test]
fn replies_stay_in_the_addressed_room_and_escape_without_breaking_a_character() -> Result<()> {
    let text = "<@here> & 内🌏".repeat(1400);
    let receipt = Uuid::new_v4();
    for channel in CHANNELS {
        let adapter = bot(channel)?;
        let mut data = message(channel, true);
        let limit = match channel {
            Channel::Telegram => {
                data["message"]["is_topic_message"] = json!(true);
                data["message"]["message_thread_id"] = json!(43);
                4096
            }
            Channel::Discord => 2000,
            Channel::Slack => {
                data["payload"]["event"]["thread_ts"] = json!("1800000000.000000");
                4000
            }
        };
        let mut addr = required(&adapter, &data)?.address;
        let payloads = adapter.replies(&addr, receipt, &text)?;
        ensure!(payloads.len() > 2);
        let mut reconstructed = String::new();
        let mut nonces = std::collections::HashSet::new();
        for payload in &payloads {
            let field = match channel {
                Channel::Telegram => {
                    ensure!(payload["chat_id"] == -5 && payload["message_thread_id"] == 43);
                    ensure!(
                        payload["link_preview_options"]["is_disabled"] == true
                            && payload.get("parse_mode").is_none()
                    );
                    "text"
                }
                Channel::Discord => {
                    ensure!(
                        payload["allowed_mentions"]["parse"] == json!([]) && payload["flags"] == 4
                    );
                    ensure!(
                        payload["enforce_nonce"] == true
                            && nonces.insert(payload["nonce"].as_str().context("missing nonce")?)
                    );
                    "content"
                }
                Channel::Slack => {
                    ensure!(
                        payload["channel"] == "C50" && payload["thread_ts"] == "1800000000.000000"
                    );
                    ensure!(
                        payload["mrkdwn"] == false
                            && payload["unfurl_links"] == false
                            && payload["unfurl_media"] == false
                    );
                    "text"
                }
            };
            let part = payload[field].as_str().context("no message text")?;
            ensure!(!part.is_empty() && part.encode_utf16().count() <= limit);
            if channel == Channel::Slack {
                ensure!(!part.contains(['<', '>']));
                reconstructed.push_str(
                    &part
                        .replace("&lt;", "<")
                        .replace("&gt;", ">")
                        .replace("&amp;", "&"),
                );
            } else {
                reconstructed.push_str(part);
            }
        }
        ensure!(reconstructed == text);
        ensure!(payloads == adapter.replies(&addr, receipt, &text)?);
        if channel == Channel::Discord {
            let notice = adapter.replies(&addr, receipt, &addr.notice())?;
            ensure!(notice[0]["nonce"] != payloads[0]["nonce"]);
            ensure!(
                notice[0]["nonce"]
                    != adapter.replies(&addr, Uuid::new_v4(), &addr.notice())?[0]["nonce"]
            );
        }
        ensure!(adapter.replies(&addr, receipt, " ").is_err());
        ensure!(
            adapter
                .replies(&addr, receipt, &"a".repeat(40_000))
                .is_err()
        );
        addr.installation.id = "other".into();
        ensure!(adapter.replies(&addr, receipt, "private").is_err());
    }
    Ok(())
}

#[test]
fn a_reply_never_includes_a_blank_part() -> Result<()> {
    for (channel, limit, field) in [
        (Channel::Telegram, 4096, "text"),
        (Channel::Discord, 2000, "content"),
        (Channel::Slack, 4000, "text"),
    ] {
        let adapter = bot(channel)?;
        let address = required(&adapter, &message(channel, false))?.address;
        let full = "a".repeat(limit);
        for text in [
            format!("{full}\n"),
            format!("{}{full}", " ".repeat(limit)),
            format!("{full}{}{full}", " ".repeat(limit)),
        ] {
            let parts = adapter.replies(&address, Uuid::new_v4(), &text)?;
            ensure!(parts.len() == text.matches(&full).count());
            ensure!(parts.iter().all(|part| part[field] == full));
        }
    }
    Ok(())
}

#[test]
fn only_success_for_the_same_destination_acknowledges_a_notice() -> Result<()> {
    use SendOutcome::*;
    for channel in CHANNELS {
        let adapter = bot(channel)?;
        let message = required(&adapter, &message(channel, false))?;
        let address = &message.address;
        let ack = match channel {
            Channel::Telegram => json!({"ok":true,"result":{"message_id":4,"chat":{"id":88}}}),
            Channel::Discord => json!({"channel_id":"50","id":"771"}),
            Channel::Slack => json!({"ok":true,"channel":"D50","ts":"1800000001.000000"}),
        };
        let limited = match channel {
            Channel::Telegram => {
                json!({"ok":false,"error_code":429,"parameters":{"retry_after":2}})
            }
            Channel::Discord => json!({"retry_after":2.0}),
            Channel::Slack => json!({"ok":false,"error":"ratelimited"}),
        };
        let header = (channel == Channel::Slack).then_some("2");
        ensure!(adapter.outcome(address, 200, None, &ack) == Sent);
        ensure!(
            adapter.outcome(address, 429, header, &limited)
                == RateLimited(Some(Duration::from_secs(2)))
        );
        ensure!(adapter.outcome(address, 429, Some("900"), &limited) == RateLimited(None));
        ensure!(adapter.outcome(address, 403, None, &ack) == Rejected);
        ensure!(adapter.outcome(address, 503, None, &ack) == Uncertain);
        ensure!(adapter.outcome(address, 503, header, &limited) == Uncertain);
        ensure!(adapter.outcome(address, 408, header, &limited) == Uncertain);
        ensure!(adapter.outcome(address, 429, Some("-1"), &limited) == RateLimited(None));
        ensure!(adapter.outcome(address, 200, None, &json!({"ok":true})) == Uncertain);
        if channel == Channel::Slack {
            for (error, outcome) in [
                ("internal_error", Uncertain),
                ("fatal_error", Uncertain),
                ("channel_not_found", Rejected),
            ] {
                let refused = json!({"ok":false,"error":error});
                ensure!(adapter.outcome(address, 200, None, &refused) == outcome);
            }
        }
        let mut wrong = address.clone();
        wrong.conversation.room = "110".into();
        ensure!(adapter.outcome(&wrong, 200, None, &ack) == Uncertain);
        wrong.installation.id = "elsewhere".into();
        ensure!(adapter.outcome(&wrong, 200, None, &ack) == Rejected);
    }
    Ok(())
}

/// An ordinary supergroup numbers its reply chains, posts Kuru's reply to the
/// room and returns no thread. That receipt must settle the first notice.
#[test]
fn a_telegram_reply_chain_uses_its_room_and_a_topic_keeps_its_thread() -> Result<()> {
    let adapter = bot(Channel::Telegram)?;
    let mut chain = message(Channel::Telegram, true);
    let room = required(&adapter, &chain)?.address;
    chain["message"]["message_thread_id"] = json!(43);
    chain["message"]["reply_to_message"] = json!({"message_id":43});
    let reply = required(&adapter, &chain)?.address;
    ensure!(reply == room && reply.conversation.thread.is_none());
    let sent = &adapter.replies(&reply, Uuid::new_v4(), &reply.notice())?[0];
    ensure!(sent.get("message_thread_id").is_none());
    let posted = json!({"ok":true,"result":{"message_id":78,"chat":{"id":-5}}});
    ensure!(adapter.outcome(&reply, 200, None, &posted) == SendOutcome::Sent);

    chain["message"]["is_topic_message"] = json!(true);
    let topic = required(&adapter, &chain)?.address;
    ensure!(topic.conversation.thread.as_deref() == Some("43"));
    ensure!(adapter.outcome(&topic, 200, None, &posted) == SendOutcome::Uncertain);
    chain["message"]["message_thread_id"] = json!(0);
    ensure!(receive(&adapter, &chain).is_err());
    Ok(())
}

#[test]
fn receipt_for_another_thread_never_completes_a_disclosure() -> Result<()> {
    for channel in [Channel::Telegram, Channel::Slack] {
        let adapter = bot(channel)?;
        let mut address = required(&adapter, &message(channel, true))?.address;
        let (ack, thread) = match channel {
            Channel::Telegram => (
                json!({"ok":true,"result":{"message_id":77,"chat":{"id":-5},"message_thread_id":22}}),
                "22",
            ),
            _ => (
                json!({"ok":true,"channel":"C50","ts":"1800000001.000000",
                       "message":{"thread_ts":"1800000000.000000"}}),
                "1800000000.000000",
            ),
        };
        ensure!(adapter.outcome(&address, 200, None, &ack) == SendOutcome::Uncertain);
        address.conversation.thread = Some("33".into());
        ensure!(adapter.outcome(&address, 200, None, &ack) == SendOutcome::Uncertain);
        address.conversation.thread = Some(thread.into());
        ensure!(adapter.outcome(&address, 200, None, &ack) == SendOutcome::Sent);
    }
    Ok(())
}

#[test]
fn self_events_non_message_frames_and_invalid_delivery_ids_do_not_reach_an_account() -> Result<()> {
    for channel in CHANNELS {
        let adapter = bot(channel)?;
        let mut echo = message(channel, true);
        let mut update = echo.clone();
        let mut bad = echo.clone();
        match channel {
            Channel::Telegram => {
                echo["message"]["from"]["id"] = json!(123);
                update["message"]["via_bot"] = json!({"id":456});
                bad["message"]["message_id"] = json!("UNEXPECTED_EVENT");
            }
            Channel::Discord => {
                echo["d"]["author"]["id"] = json!("123");
                update["t"] = json!("MESSAGE_UPDATE");
                bad["d"]["id"] = json!("UNEXPECTED_EVENT");
            }
            Channel::Slack => {
                echo["payload"]["event"]["user"] = json!("U123");
                update["payload"]["event"]["subtype"] = json!("message_changed");
                bad["payload"]["event"]["ts"] = json!("UNEXPECTED_EVENT");
            }
        }
        ensure!(receive(&adapter, &echo)?.is_none());
        ensure!(receive(&adapter, &update)?.is_none());
        let Err(error) = receive(&adapter, &bad) else {
            anyhow::bail!("invalid delivery was not rejected")
        };
        ensure!(!format!("{error:#}").contains("UNEXPECTED_EVENT"));
    }
    Ok(())
}

#[test]
fn file_metadata_never_turns_an_unsupported_upload_into_a_plain_text_submission() -> Result<()> {
    let slack = bot(Channel::Slack)?;
    let mut data = message(Channel::Slack, false);
    data["payload"]["event"]["files"] = json!({"text":"incomplete"});
    ensure!(receive(&slack, &data).is_err());
    let image = "https://files.slack.com/files-pri/X/photo";
    data["payload"]["event"]["files"] = json!([{"url_private":image,"mimetype":"image/jpeg"}]);
    let Body::Attachment { file, .. } = required(&slack, &data)?.body else {
        anyhow::bail!("missing Slack image handoff");
    };
    ensure!(file.kind() == MediaKind::Image && file.reference() == image);
    data["payload"]["event"]["files"][0]["url_private_download"] = json!("malformed field");
    ensure!(matches!(required(&slack, &data)?.body, Body::Unsupported));
    let telegram = bot(Channel::Telegram)?;
    let mut data = message(Channel::Telegram, false);
    let payload = &mut data["message"];
    payload
        .as_object_mut()
        .context("missing message")?
        .remove("text");
    payload["caption"] = json!("caption");
    payload["audio"] = json!({"file_id":"opaque","file_unique_id":"unique-opaque","mime_type":"audio/mpeg; comment=ignored"});
    let Body::Attachment { file, .. } = required(&telegram, &data)?.body else {
        anyhow::bail!("missing audio handoff");
    };
    ensure!(file.kind() == MediaKind::Voice && file.mime_hint() == Some("audio/mpeg"));
    for invalid in ["", "includes space", &"x".repeat(4097)] {
        data["message"]["audio"]["file_id"] = json!(invalid);
        ensure!(matches!(
            required(&telegram, &data)?.body,
            Body::Unsupported
        ));
    }
    Ok(())
}
