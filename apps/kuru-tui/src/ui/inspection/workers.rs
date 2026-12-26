//! Private, revision-pinned worker inspection. Navigation carries an index
//! under the captured session, never a transcript or a command made of text.
use super::*;
use kuru_core::ContentBlock;
use kuru_memory::{WorkerInfo, WorkerOutcome, WorkerPage, WorkerTranscript};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug)]
enum Selection {
    List(usize),
    Worker(usize),
    Next,
}

#[derive(Clone, Debug)]
pub(in crate::ui) struct Page {
    source: WorkerPage,
    selection: Selection,
}

impl Page {
    pub(super) fn help(&self, keys: &Keys) -> String {
        match self.selection {
            Selection::Worker(_) => legend!(keys, "", ReviewBack => "←", " workers · ", ReviewClose => "Esc", " close"),
            _ if self.source.rows().is_empty() => legend!(keys, "", ReviewClose => "Esc", " close"),
            _ if self.source.has_more() => legend!(keys, "", ReviewInspect => "Enter", " open · ", ReviewNextPage => "→", " next · ", ReviewClose => "Esc", " close"),
            _ => legend!(keys, "", ReviewInspect => "Enter", " open · ", ReviewClose => "Esc", " close"),
        }.into()
    }

    pub(super) fn key(&self, key: KeyCode, row: usize) -> Option<Request> {
        let selection = match (self.selection, key) {
            (Selection::Worker(index), KeyCode::Left) => Selection::List(index),
            (Selection::List(_), KeyCode::Enter) if row < self.source.rows().len() => {
                Selection::Worker(row)
            }
            (Selection::List(_), KeyCode::Right) if self.source.has_more() => Selection::Next,
            _ => return None,
        };
        Some(Request::Workers(Box::new(Self {
            source: self.source.clone(),
            selection,
        })))
    }
}

pub(super) async fn open(
    harness: &Harness,
    previous: Option<Box<Page>>,
    cancellation: &CancellationToken,
) -> Result<Panel> {
    tokio::select! {
        biased;
        () = cancellation.cancelled() => anyhow::bail!("worker review cancelled"),
        result = async {
            let panel = read(harness, previous).await?;
            // A linked checkout can move or be replaced while a page loads.
            harness.workspace_project().revalidate_async().await?;
            Ok(panel)
        } => result,
    }
}

async fn read(harness: &Harness, previous: Option<Box<Page>>) -> Result<Panel> {
    let mut page = match previous {
        Some(page) => page,
        None => Box::new(Page {
            source: harness.worker_history().await?,
            selection: Selection::List(0),
        }),
    };
    ensure!(
        page.source.belongs_to(
            harness.memory(),
            harness.workspace_project(),
            &harness.session.id
        )?,
        "worker session changed"
    );
    let selected = match page.selection {
        Selection::Worker(index) => {
            let record = page.source.read(index).await?;
            return transcript(page, record);
        }
        Selection::Next => {
            if page.source.advance().await? {
                0
            } else {
                page.source.rows().len().saturating_sub(1)
            }
        }
        Selection::List(index) => index,
    };
    page.selection = Selection::List(selected);
    let rows = page
        .source
        .rows()
        .iter()
        .map(|info| {
            let title = label(info);
            Row::new(&title, format!("{title}\n{}", identity(info)))
        })
        .collect();
    let mut panel = Panel::new(
        Screen::Workers(page),
        "Private workers",
        format!("Session {}", harness.session.id),
    );
    panel.rows = rows;
    panel.select(selected);
    if panel.rows.is_empty() {
        panel.notice = "This session has no worker transcripts".into();
    }
    Ok(panel)
}

fn label(info: &WorkerInfo) -> String {
    let status = match info.outcome {
        Some(WorkerOutcome::Returned) => "returned",
        Some(WorkerOutcome::Limited) => "limited",
        Some(WorkerOutcome::Failed) => "failed",
        Some(WorkerOutcome::Cancelled) => "cancelled",
        None => "unconfirmed",
    };
    format!(
        "Worker {} for {} · {status} · turn {}",
        info.origin.ordinal, info.origin.part, info.origin.turn_id
    )
}

fn identity(info: &WorkerInfo) -> String {
    let mut text = format!("Turn {}\nWorker ID {}", info.origin.turn_id, info.id);
    if let Some(parent) = &info.origin.parent {
        text.push_str(&format!("\nParent worker {parent}"));
    }
    text
}

fn transcript(page: Box<Page>, record: WorkerTranscript) -> Result<Panel> {
    let mut panel = Panel::new(
        Screen::Workers(page),
        "Private worker transcript",
        label(&record.info),
    );
    panel.rows.push(Row::new(
        "Brief",
        format!("{}\n\n{}", identity(&record.info), record.brief),
    ));
    for message in record.messages {
        for block in message.blocks {
            let row = match block {
                ContentBlock::Text { text } => Row::new("Worker reply", text),
                ContentBlock::ToolUse {
                    name,
                    id,
                    arguments,
                    ..
                } => Row::new(
                    format!("Tool · {name}"),
                    format!("{name} · {id}\n\n{arguments}"),
                ),
                ContentBlock::ToolResult {
                    call_id,
                    output,
                    is_error,
                } => {
                    let result = match output {
                        serde_json::Value::String(text) => text,
                        other => other.to_string(),
                    };
                    Row::new(
                        if is_error {
                            "Tool error"
                        } else {
                            "Tool result"
                        },
                        format!("Call {call_id}\n\n{result}"),
                    )
                }
                _ => anyhow::bail!("invalid worker message"),
            };
            panel.rows.push(row);
        }
    }
    Ok(panel)
}
