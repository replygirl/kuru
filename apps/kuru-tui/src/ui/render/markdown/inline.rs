//! Take only matched delimiter offsets from CommonMark. Source slices keep
//! escapes, punctuation, unsupported syntax and search positions intact.

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};

use super::*;
use layout::Destination;

struct Anchor<'a> {
    end: usize,
    destination: &'a str,
}

pub(super) fn inline<'a>(
    theme: &Theme,
    text: &'a str,
    base: Style,
    hyperlinks: bool,
) -> Vec<Run<'a>> {
    if !text.contains(['*', '_', '~', '`', '[']) {
        return vec![Run::new(text, base)];
    }
    let mut runs = Vec::new();
    let mut cursor = 0;
    let mut selected = base;
    let mut styles = Vec::new();
    let mut anchor = None;
    let mut link = None;
    let mut literal_until = 0;
    // Markdown parsers can treat punctuation in a bare URL as emphasis.
    // Advance once per token even if it contains many paired delimiters.
    let mut addresses = text
        .split_whitespace()
        .filter_map(|word| {
            let scheme = word.find("://")?;
            let start = word.as_ptr() as usize - text.as_ptr() as usize;
            Some(start + scheme..start + word.len())
        })
        .peekable();
    let options = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_MATH;
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        if range.end <= literal_until {
            continue;
        }
        let raw = &text[range.clone()];
        let mut copy_to = |end: usize| {
            if cursor < end {
                runs.push(Run {
                    text: &text[cursor..end],
                    style: selected,
                    link,
                });
            }
        };
        match event {
            Event::Html(_) | Event::InlineHtml(_) => return vec![Run::new(text, base)],
            Event::Start(Tag::Image { .. }) => literal_until = range.end,
            Event::Start(Tag::Link {
                link_type: LinkType::Inline,
                dest_url,
                ..
            }) => {
                let Some((label, destination)) = simple_link(raw, &dest_url) else {
                    literal_until = range.end;
                    continue;
                };
                copy_to(range.start);
                let label_style = selected
                    .patch(style(theme, BLUE))
                    .add_modifier(Modifier::UNDERLINED);
                let target = Destination {
                    source: destination,
                    clickable: hyperlinks && safe_link(label, destination),
                };
                if label == destination {
                    // A URL can itself contain paired underscores or asterisks.
                    // Never style away characters from a visible destination.
                    runs.push(Run {
                        text: label,
                        style: label_style,
                        link: Some(target),
                    });
                    literal_until = range.end;
                    cursor = range.end;
                    continue;
                }
                cursor = range.start + 1;
                styles.push(selected);
                selected = label_style;
                link = target.clickable.then_some(target);
                anchor = Some(Anchor {
                    end: cursor + label.len(),
                    destination,
                });
            }
            Event::End(TagEnd::Link) => {
                if let Some(Anchor { end, destination }) = anchor.take() {
                    copy_to(end);
                    cursor = range.end;
                    selected = styles.pop().unwrap_or(base);
                    if link.take().is_none() {
                        runs.push(Run::new(" (", selected));
                        runs.push(Run::new(destination, selected));
                        runs.push(Run::new(")", selected));
                    }
                }
            }
            Event::Start(tag @ (Tag::Strong | Tag::Emphasis | Tag::Strikethrough)) => {
                let (size, modifier) = match tag {
                    Tag::Strong => (2, Modifier::BOLD),
                    Tag::Strikethrough => (2, Modifier::CROSSED_OUT),
                    _ => (1, Modifier::ITALIC),
                };
                // Adjacent operators, extension globs and single tildes are
                // often source notation, even when delimiters happen to pair.
                while addresses.next_if(|url| url.end <= range.start).is_some() {}
                if addresses
                    .peek()
                    .is_some_and(|url| url.contains(&range.start))
                    || (tag == Tag::Strikethrough
                        && !(raw.starts_with("~~") && raw.ends_with("~~")))
                    || raw.starts_with("*.")
                    || raw.starts_with("*/")
                    || raw.starts_with("**/")
                    || raw.ends_with("/*")
                    || (text[..range.start].ends_with(char::is_alphanumeric)
                        && text[range.end..].starts_with(char::is_alphanumeric))
                {
                    literal_until = range.end;
                    continue;
                }
                copy_to(range.start);
                cursor = range.start + size;
                styles.push(selected);
                selected = selected.add_modifier(modifier);
            }
            Event::End(tag @ (TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough)) => {
                let size = if tag == TagEnd::Emphasis { 1 } else { 2 };
                copy_to(range.end - size);
                cursor = range.end;
                selected = styles.pop().unwrap_or(base);
            }
            Event::Code(_) => {
                let ticks = raw.len() - raw.trim_start_matches('`').len();
                copy_to(range.start);
                let mut code = selected.patch(code_style(theme));
                if code.bg.is_none() {
                    code = code.add_modifier(Modifier::REVERSED);
                }
                runs.push(Run {
                    text: &raw[ticks..raw.len() - ticks],
                    style: code,
                    link,
                });
                cursor = range.end;
            }
            _ => {}
        }
    }
    if cursor < text.len() {
        runs.push(Run::new(&text[cursor..], selected));
    }
    runs
}

fn simple_link<'a>(raw: &'a str, parsed: &str) -> Option<(&'a str, &'a str)> {
    let body = raw.strip_prefix('[')?.strip_suffix(')')?;
    let label = body.strip_suffix(parsed)?.strip_suffix("](")?;
    let destination = &body[label.len() + 2..];
    (!label.trim().is_empty() && !destination.is_empty()).then_some((label, destination))
}

pub(super) fn safe_link(label: &str, destination: &str) -> bool {
    // Restrict clickable labels to plain words or the exact target. An
    // alternate domain, path, scheme or hidden direction mark stays inert.
    if label != destination
        && !label
            .chars()
            .all(|ch| ch.is_alphanumeric() || " -_*~".contains(ch))
    {
        return false;
    }
    destination.len() <= 2048
        && destination
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'\\' | b'<' | b'>' | b'"'))
        && (destination.starts_with("https://") || destination.starts_with("http://"))
        && !destination.contains(":///")
        && destination.split('%').skip(1).all(|escaped| {
            escaped
                .get(..2)
                .and_then(|digits| u8::from_str_radix(digits, 16).ok())
                .is_some_and(|byte| !byte.is_ascii_control())
        })
        && url::Url::parse(destination).is_ok_and(|url| {
            url.has_host() && url.username().is_empty() && url.password().is_none()
        })
}
