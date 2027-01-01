//! The terminal owns installation. Rendering and copied views hold only a
//! snapshot of progress. No completion callback can select a reviewer.
use super::*;
use crate::permission_store::review::Invitation;
use kuru_connectors::permissions::local::{DOWNLOAD_BYTES, LocalReviewer, ModelFiles};

pub(in crate::ui) const MIB: u64 = DOWNLOAD_BYTES.div_ceil(1024 * 1024);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum State {
    #[default]
    Unavailable,
    Missing,
    Installed,
    Downloading(u8),
    Removing,
}

pub(in crate::ui) struct Controller {
    pub(in crate::ui) preferences: Preferences,
    pub(in crate::ui) reviewer: Option<Arc<LocalReviewer>>,
    files: Option<ModelFiles>,
    invitation: Option<Invitation>,
    job: Option<Job>,
}

impl Panel {
    pub(in crate::ui) fn offer(&self, width: usize) -> Option<String> {
        if !self.invite {
            return None;
        }
        let long = format!("Optional local reviewer · {MIB} MiB · /permissions local");
        let short = format!("/permissions local · {MIB} MiB");
        [long, short]
            .into_iter()
            .find(|s| s.chars().count() <= width)
    }

    pub(super) fn choose(&mut self, selected: ReviewSource) {
        self.select(Tab::Review);
        self.choosing = true;
        self.index = match selected {
            ReviewSource::Provider => 0,
            ReviewSource::Jev => 1,
            ReviewSource::Local => 2,
        };
    }

    pub(super) fn reviewer_rows(&self, selected: ReviewSource) -> Vec<String> {
        let mark = |s| if s == selected { " · selected" } else { "" };
        let local = match self.model {
            State::Unavailable => "storage unavailable".into(),
            State::Missing => format!("download {MIB} MiB"),
            State::Installed => "installed".into(),
            State::Downloading(0) => "cancel download".into(),
            State::Downloading(n) => format!("{n}% · cancel download"),
            State::Removing => "removing".into(),
        };
        let mut rows = vec![
            format!("Current provider{}", mark(ReviewSource::Provider)),
            format!("Jev · TypeSafe{}", mark(ReviewSource::Jev)),
            format!("Local{} · {local}", mark(ReviewSource::Local)),
        ];
        if self.model == State::Installed {
            rows.push(format!("Reinstall local model · {MIB} MiB"));
            rows.push("Remove local model".into());
        }
        rows
    }

    pub(super) fn reviewer_detail(&self) -> String {
        match self.index {
            0 => "Use the active provider for this checkout. Review sends the request, guidance and tool arguments to it.",
            1 => "Use Jev with TYPESAFE_API_KEY. You can review what goes to TypeSafe before switching.",
            2 if matches!(self.model, State::Downloading(_)) => "Chat stays available. Cancel here or with /permissions local cancel. Local will ask until ready.",
            2 if self.model == State::Unavailable => "Check your private data directory and reopen Kuru. Local will ask if the model cannot load.",
            3 => "Replace the shared weights and select Local here. A failed download preserves the previous model.",
            4 => "Free the space for every checkout on this device. Checkouts set to Local will ask you.",
            _ => "HuKoTuH/auto-mode-reviewer-0.6b · runs on your CPU for simple docs and checks. Other actions ask. Your chat still uses its provider.",
        }.into()
    }

    pub(super) fn reviewer_command(&self) -> &'static str {
        match self.index {
            0 => "reviewer provider",
            1 => "reviewer jev",
            2 if matches!(self.model, State::Downloading(_)) => "local cancel",
            3 => "local reinstall",
            4 => "local remove",
            _ => "reviewer local",
        }
    }
}

impl View {
    pub(in crate::ui) fn local_progress(&mut self, percent: u8) -> bool {
        // Changing numbered menu text discards a half-typed choice.
        // Announce progress separately and keep the actions stable.
        if self.linear {
            self.automatic.model = State::Downloading(0);
            if percent.is_multiple_of(25) && percent > 0 && percent < 100 {
                self.notify(format!("Local reviewer · {percent}% downloaded"));
                return true;
            }
            return false;
        }
        self.automatic.model = State::Downloading(percent);
        self.permission_rows.is_some() && self.automatic.choosing
    }
}

struct Job {
    transfer: JoinHandle<Result<()>>,
    progress: Option<watch::Receiver<u8>>,
}

pub(in crate::ui) enum Update {
    Progress(u8),
    Finished(std::result::Result<Result<()>, tokio::task::JoinError>),
}

impl Controller {
    pub(in crate::ui) fn new(preferences: Preferences, panel: &mut Panel) -> Self {
        let files = preferences.models().ok();
        let reviewer = files.clone().map(LocalReviewer::new).map(Arc::new);
        let mut this = Self {
            preferences,
            files,
            reviewer,
            invitation: None,
            job: None,
        };
        this.refresh(panel);
        if panel.model == State::Missing {
            this.invitation = this.preferences.invitation().ok().flatten();
            panel.invite = this.invitation.is_some();
        }
        this
    }

    pub(super) fn refresh(&self, panel: &mut Panel) {
        if self.job.is_none() {
            panel.model = match self.files.as_ref().and_then(|files| files.installed().ok()) {
                Some(false) => State::Missing,
                Some(true) => State::Installed,
                None => State::Unavailable,
            };
        }
    }

    pub(in crate::ui) fn after_paint(&mut self, view: &mut View) {
        if let Some(invitation) = self.invitation.take() {
            if view.targets.model_offer {
                // Missing this optional marker only repeats the next invitation.
                let _ = self.preferences.record(invitation);
            } else {
                view.automatic.invite = false;
            }
        }
    }

    fn begin_change(&self) -> Option<ModelFiles> {
        if self.job.is_some() {
            return None;
        }
        let files = self.files.clone()?;
        self.reviewer.as_ref()?.set_updating(true);
        Some(files)
    }

    pub(super) fn install(&mut self, panel: &mut Panel) {
        let Some(files) = self.begin_change() else {
            return;
        };
        let (tx, rx) = watch::channel(0);
        let transfer = tokio::spawn(async move {
            files
                .install(|bytes| {
                    // Coalesce packet updates even on very fast connections.
                    let percent = (bytes * 100 / DOWNLOAD_BYTES) as u8;
                    tx.send_if_modified(|current| {
                        if percent == *current {
                            return false;
                        }
                        *current = percent;
                        true
                    });
                })
                .await
        });
        panel.model = State::Downloading(0);
        self.job = Some(Job {
            transfer,
            progress: Some(rx),
        });
    }

    pub(super) fn remove(&mut self, panel: &mut Panel) {
        let Some(files) = self.begin_change() else {
            return;
        };
        let reviewer = self.reviewer.clone();
        let transfer = tokio::spawn(async move {
            tokio::task::spawn_blocking(move || files.remove()).await??;
            if let Some(reviewer) = reviewer {
                reviewer.unload().await;
            }
            Ok(())
        });
        panel.model = State::Removing;
        self.job = Some(Job {
            transfer,
            progress: None,
        });
    }

    pub(super) fn cancel(&self) -> bool {
        if let Some(job) = &self.job
            && job.progress.is_some()
            && !job.transfer.is_finished()
        {
            job.transfer.abort();
            return true;
        }
        false
    }

    pub(in crate::ui) async fn next(controller: &mut Option<Self>) -> Update {
        let Some(job) = controller.as_mut().and_then(|c| c.job.as_mut()) else {
            return std::future::pending().await;
        };
        if let Some(progress) = &mut job.progress
            && progress.changed().await.is_ok()
        {
            return Update::Progress(*progress.borrow_and_update());
        }
        Update::Finished((&mut job.transfer).await)
    }

    pub(in crate::ui) fn update(&mut self, view: &mut View, update: Update) -> bool {
        match update {
            Update::Progress(percent) => view.local_progress(percent),
            Update::Finished(result) => {
                self.job = None;
                if let Some(reviewer) = &self.reviewer {
                    reviewer.set_updating(false);
                }
                let removing = view.automatic.model == State::Removing;
                self.refresh(&mut view.automatic);
                if view.automatic.choosing {
                    view.automatic.index = view.automatic.index.min(2);
                }
                let notice = match result {
                    Ok(Ok(())) if removing => "Local model removed · Local now asks you",
                    Ok(Ok(())) => "Local model installed · /permissions review",
                    Err(e) if e.is_cancelled() => "Download canceled · /permissions local to retry",
                    _ if removing => "Could not remove model · check whether it is in use",
                    _ => {
                        "Download failed · check network and disk space · /permissions local to retry"
                    }
                };
                if view.automatic.choosing && view.automatic.confirm.is_none() {
                    view.permission_notice(notice);
                } else {
                    view.notify(notice);
                }
                true
            }
        }
    }

    pub(in crate::ui) async fn stop(&mut self) {
        self.cancel();
        if let Some(job) = self.job.take() {
            let _ = job.transfer.await;
        }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.cancel();
    }
}
