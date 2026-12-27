//! Local controls never need the actor driver's turn lock.

use super::{Harness, View, tool_cards};
use futures::future::BoxFuture;
use kuru_connectors::{JobInfo, JobOutput, JobStatus, SessionJobs};

pub(super) struct Local {
    reader: SessionJobs,
    pending: Option<BoxFuture<'static, String>>,
}

impl Local {
    pub(super) fn new(harness: &Harness) -> Self {
        Self {
            reader: harness.session_jobs(),
            pending: None,
        }
    }

    pub(super) fn selected(&mut self, harness: &Harness) {
        if self.reader.session_id() != harness.session.id {
            *self = Self::new(harness);
        }
    }

    pub(super) fn stopping(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) async fn stopped(&mut self) -> String {
        let report = self.pending.as_mut().expect("guarded shell job stop").await;
        self.pending = None;
        report
    }

    pub(super) fn publish(&self, view: &mut View, report: String) {
        if self.reader.session_id() == view.session {
            view.transcript.push(("jobs".into(), report));
            view.show_scene = false;
            view.scroll = 0;
        }
    }

    pub(super) fn command(&mut self, view: &mut View, args: &str) {
        if self.reader.session_id() != view.session {
            view.notify("Session changed · try /jobs again");
            return;
        }
        let mut fields = args.split_whitespace();
        let report = match (fields.next(), fields.next(), fields.next()) {
            (None, None, None) => {
                let mut lines = self
                    .reader
                    .list()
                    .into_iter()
                    .map(status)
                    .collect::<Vec<_>>();
                if lines.is_empty() {
                    lines.push("No background commands in this session".into());
                } else {
                    lines.push("/jobs ID reads new output · /jobs stop ID ends the tree".into());
                }
                lines.join("\n")
            }
            (Some("stop"), Some(handle), None) if !self.stopping() => {
                let reader = self.reader.clone();
                let handle = handle.to_owned();
                self.pending = Some(Box::pin(async move {
                    reader
                        .stop(&handle)
                        .await
                        .map(status)
                        .unwrap_or_else(|e| e.to_string())
                }));
                "Stopping background command…".into()
            }
            (Some("stop"), Some(_), None) => "A stop is already pending".into(),
            (Some("stop"), None, None) => "Use /jobs stop ID".into(),
            (Some(handle), None, None) => self
                .reader
                .read(handle)
                .map(display)
                .unwrap_or_else(|e| e.to_string()),
            _ => "Use /jobs, /jobs ID or /jobs stop ID".into(),
        };
        self.publish(view, report);
    }
}

fn status(job: JobInfo) -> String {
    let state = match job.status {
        JobStatus::Starting => "starting".into(),
        JobStatus::Running => "running".into(),
        JobStatus::Exited {
            exit_code: Some(code),
            ..
        } => format!("exited {code}"),
        JobStatus::Exited { .. } => "exited without a code".into(),
        JobStatus::Stopped => "stopped".into(),
        JobStatus::Failed => "failed".into(),
        JobStatus::CleanupUnconfirmed => "cleanup unconfirmed · ownership retained".into(),
    };
    match job.kuru_shell {
        Some(profile) => format!("{} · {state} · {profile}", job.handle),
        None => format!("{} · {state}", job.handle),
    }
}

fn display(output: JobOutput) -> String {
    let mut lines = vec![status(output.job)];
    if output.skipped_bytes > 0 {
        lines.push(format!(
            "{} B of earlier output omitted",
            output.skipped_bytes
        ));
    }
    for (label, text) in [("stdout", output.stdout), ("stderr", output.stderr)] {
        if !text.is_empty() {
            lines.push(format!("{label} · untrusted\n{}", tool_cards::safe(&text)));
        }
    }
    if lines.len() == 1 {
        lines.push("No new output".into());
    }
    lines.join("\n")
}
