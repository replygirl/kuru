//! Search text, opaque references and retained words stay in the private
//! review panel. Keyboard navigation issues only a bare internal /search.
use super::*;
use kuru_memory::{SearchAddress, SearchQuery, SearchRequest};

#[derive(Clone, Debug)]
pub(in crate::ui) struct Page {
    query: SearchQuery,
    selected: usize,
    previous: Vec<Option<String>>,
    next: Option<String>,
    source: Option<String>,
}

pub(super) async fn open(
    harness: &Harness,
    args: &str,
    previous: Option<Box<Page>>,
    cancellation: &CancellationToken,
) -> Result<Panel> {
    let mut page = if let Some(previous) = previous {
        previous
    } else {
        let Some(query) = crate::cli::search::Search::terminal(args) else {
            let mut panel = Panel::new(Screen::Unavailable, "Search project", String::new());
            panel.notice =
                "/search [--owner ID] [--session ID] [--kind KIND] [--tools] TEXT".into();
            return Ok(panel);
        };
        Box::new(Page {
            query,
            selected: 0,
            previous: Vec::new(),
            next: None,
            source: None,
        })
    };
    let request = match &page.source {
        Some(source) => SearchRequest::Open {
            source: source.clone(),
        },
        None => SearchRequest::Find {
            query: page.query.clone(),
        },
    };
    let result = tokio::select! {
        biased;
        () = cancellation.cancelled() => anyhow::bail!("search cancelled"),
        result = harness.memory().search(request) => result?,
    };
    let source = page.source.is_some();
    let title = if source {
        "Search source"
    } else {
        "Search project"
    };
    let context = if source {
        "Current contents · project memory".to_string()
    } else {
        page.next = result.next;
        format!("Page {} · {}", page.previous.len() + 1, page.query.query)
    };
    let selected = page.selected;
    let mut panel = Panel::new(Screen::Search(page), title, context);
    if result.hits.is_empty() {
        panel.notice = "No matching records".into();
    } else if result.truncated {
        panel.notice = if source {
            "Showing the beginning of this source".into()
        } else {
            "More than 1,024 matches. Narrow the query for other records.".into()
        };
    }
    for hit in result.hits {
        let kind = serde_json::to_value(hit.kind)?;
        let kind = kind.as_str().context("invalid search kind")?;
        let id = match hit.address {
            SearchAddress::Message { id } => format!("{} #{}", kind, id.sequence),
            SearchAddress::Summary { id } => format!("summary {id}"),
            SearchAddress::Profile { reference } => format!("profile {reference}"),
        };
        let owner = match hit.mode {
            Some(mode) => format!("{} · {mode}", hit.owner),
            None => hit.owner,
        };
        let session = hit.session.as_deref().unwrap_or("unknown");
        let detail = format!("{id} · {owner}\nSession {session}\n\n{}", hit.excerpt);
        let mut row = Row::new(format!("{kind} · {}", hit.excerpt), detail);
        row.id = Some(hit.source);
        panel.rows.push(row);
    }
    if !source {
        panel.select(selected);
    }
    Ok(panel)
}

impl Page {
    pub(super) fn help(&self, keys: &crate::ui::Keys) -> String {
        if self.source.is_some() {
            return legend!(keys, "", ReviewBack => "←", " results · ", ReviewPageUp/ReviewPageDown => "PgUp/PgDn", " scroll · ", ReviewClose => "Esc", " close").into();
        }
        let back = if self.previous.is_empty() {
            "".into()
        } else {
            legend!(keys, "", ReviewBack => "←", " previous · ")
        };
        let more = if self.next.is_some() {
            legend!(keys, "", ReviewNextPage => "→", " next · ")
        } else {
            "".into()
        };
        format!(
            "{} select · {} open · {back}{more}{} close",
            keys.pair(
                crate::ui::KeyAction::ReviewPrevious,
                crate::ui::KeyAction::ReviewNext,
                "↑↓"
            ),
            keys.hint(crate::ui::KeyAction::ReviewInspect, "Enter"),
            keys.hint(crate::ui::KeyAction::ReviewClose, "Esc")
        )
    }

    pub(super) fn select(
        &mut self,
        key: KeyCode,
        selected: usize,
        rows: &[Row],
    ) -> Option<Request> {
        match key {
            KeyCode::Left if self.source.is_some() => self.source = None,
            _ if self.source.is_some() => return None,
            KeyCode::Enter => {
                self.source = Some(rows.get(selected)?.id.clone()?);
                self.selected = selected;
            }
            KeyCode::Right => {
                let token = self.next.take()?;
                self.previous.push(self.query.cursor.replace(token));
                self.selected = 0;
            }
            KeyCode::Left => {
                self.query.cursor = self.previous.pop()?;
                self.selected = 0;
            }
            _ => return None,
        }
        Some(Request::Search(Box::new(self.clone())))
    }
}
