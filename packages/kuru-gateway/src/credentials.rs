//! Local launchers validate one installation at a time. These checks keep
//! unexpected lines, control characters and a mismatched Slack token pair
//! out of the native credential store. The service verifies the identity.
use crate::Channel;

pub fn credentials_valid(channel: Channel, bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut lines = text.lines();
    let first = lines.next().unwrap_or_default();
    let second = lines.next();
    if lines.next().is_some() || !token(first) {
        return false;
    }
    match channel {
        Channel::Telegram => second.is_none() && telegram_token(first),
        Channel::Discord => {
            second.is_none() && first.split('.').count() == 3 && first.split('.').all(field)
        }
        Channel::Slack => {
            first.strip_prefix("xoxb-").is_some_and(field)
                && second
                    .is_some_and(|app| token(app) && app.strip_prefix("xapp-").is_some_and(field))
        }
    }
}

fn token(value: &str) -> bool {
    !value.is_empty() && value.len() <= 1024 && value.bytes().all(|b| b.is_ascii_graphic())
}

fn field(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

pub(super) fn telegram_token(value: &str) -> bool {
    token(value)
        && value.split_once(':').is_some_and(|(id, secret)| {
            id.parse::<u64>()
                .is_ok_and(|n| n > 0 && n.to_string() == id)
                && field(secret)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_expected_lines_and_service_are_allowed() {
        for (channel, secret) in [
            (Channel::Telegram, "17:synthetic_T"),
            (Channel::Discord, "d0.c1.token-D"),
            (Channel::Slack, "xoxb-token1\nxapp-token2"),
        ] {
            for value in [
                secret.to_owned(),
                format!("{secret}\n"),
                format!("{}\r\n", secret.replace('\n', "\r\n")),
            ] {
                for platform in [Channel::Telegram, Channel::Discord, Channel::Slack] {
                    assert_eq!(
                        credentials_valid(platform, value.as_bytes()),
                        platform == channel
                    );
                }
            }
            for bytes in [
                vec![255],
                vec![],
                format!("{secret}\n\n").into_bytes(),
                format!(" {secret}").into_bytes(),
                format!("{secret}\0").into_bytes(),
                format!("{secret}\nextra").into_bytes(),
            ] {
                assert!(!credentials_valid(channel, &bytes));
            }
        }
        assert!(!credentials_valid(Channel::Slack, b"xapp-one\nxoxb-two"));
        assert!(!credentials_valid(Channel::Slack, b"xoxb-bot"));
        assert!(!credentials_valid(Channel::Discord, b"d0..d3"));
        assert!(!credentials_valid(Channel::Telegram, b"17:../file"));
    }
}
