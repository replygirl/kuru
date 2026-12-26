//! Opt-in terminal speech. Only a fresh, public answer enters playback.
//! Dictation can edit the local draft and cannot dispatch a command.
use super::{KeyAction, Keys, TerminalEvent, View, control, transcript};
use crate::authentication::session::Account;
use kuru_connectors::{Provider, SubscriptionSession, speech::Voice};
use kuru_runtime::{CancellationToken, control::catalog::LocalOperation};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

mod jobs;
#[cfg(test)]
mod tests;

const HELP: &str = "/voice local | chatgpt | read on|off | assign NAME kal|slt | stop | off";
const SIGN_IN: &str = "ChatGPT dictation needs a current sign-in. Use /login or /voice local.";

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum State {
    #[default]
    Idle,
    Recording,
    Recognizing,
    Playing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Source {
    Local,
    ChatGpt,
}

#[derive(Debug, Clone, PartialEq)]
struct Speech {
    voice: Voice,
    text: String,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Panel {
    source: Option<Source>,
    read: bool,
    assigned: BTreeMap<String, Voice>,
    state: State,
    pending: VecDeque<Speech>,
}

impl Panel {
    pub(super) fn visible(&self) -> bool {
        self.source.is_some() || self.read
    }

    pub(super) fn claims_cancel(&self, keys: &Keys, event: &TerminalEvent) -> bool {
        self.state == State::Playing && keys.pressed(KeyAction::Cancel, event)
    }

    fn source_name(&self) -> &'static str {
        match self.source {
            None => "off",
            Some(Source::Local) => "local",
            Some(Source::ChatGpt) => "ChatGPT",
        }
    }

    pub(super) fn shows_activity(&self, columns: usize) -> bool {
        let required = match self.state {
            State::Idle => return false,
            State::Recording => "Recording · ".chars().count() + self.source_name().len(),
            State::Recognizing => "Transcribing · ".chars().count() + self.source_name().len(),
            State::Playing => "Playing · local".chars().count(),
        };
        columns >= required
    }

    pub(super) fn label(&self, keys: &Keys) -> String {
        let source = self.source_name();
        let toggle = keys.hint(KeyAction::Dictate, "Alt+V");
        let cancel = keys.hint(KeyAction::Cancel, "Esc");
        let read = if self.read { "local" } else { "off" };
        match self.state {
            State::Recording => {
                format!("Recording · {source} · {toggle} finish · {cancel} discard")
            }
            State::Recognizing => format!("Transcribing · {source} · {cancel} cancel"),
            State::Playing => format!("Playing · local · {cancel} stop · Mic {source}"),
            State::Idle if self.source.is_none() => format!("Mic off · Read aloud {read}"),
            State::Idle => format!("{toggle} dictate · {source} · Read aloud {read}"),
        }
    }

    pub(super) fn offer(
        &mut self,
        transcript: &super::Transcript,
        id: &transcript::ItemId,
        speaker: &str,
    ) {
        if !self.read {
            return;
        }
        let Some((item, text)) = transcript.public_text(id) else {
            return;
        };
        if item.origin != transcript::Origin::Reply || text.trim().is_empty() {
            return;
        }
        // Bound the cost even if another client fills the turn queue.
        const MAX_PENDING: usize = 8;
        if self.pending.len() >= MAX_PENDING {
            return;
        }
        let voice = self.assigned.get(speaker).copied().unwrap_or(Voice::Slt);
        self.pending.push_back(Speech {
            voice,
            text: format!("{speaker}. {text}"),
        });
    }

    fn update(&mut self, args: &str, keys: &Keys) -> String {
        match args {
            "" => return format!("{} · {HELP}", self.label(keys)),
            "local" => self.source = Some(Source::Local),
            "chatgpt" => self.source = Some(Source::ChatGpt),
            "read on" => self.read = true,
            "read off" => self.read = false,
            "off" => {
                *self = Self::default();
                return "Voice off".into();
            }
            "stop" => return "Voice stopped".into(),
            _ => {
                let Some((name, voice)) = args
                    .strip_prefix("assign ")
                    .and_then(|s| s.rsplit_once(' '))
                else {
                    return HELP.into();
                };
                let name = name.trim();
                if name.is_empty() || name.len() > 256 || name.chars().any(char::is_control) {
                    return HELP.into();
                }
                let selected = match voice {
                    "kal" => Voice::Kal,
                    "slt" => Voice::Slt,
                    _ => return HELP.into(),
                };
                if self.assigned.len() >= 128 && !self.assigned.contains_key(name) {
                    return "Voice assignment limit reached. /voice off clears assignments.".into();
                }
                self.assigned.insert(name.into(), selected);
                return format!("Assigned local voice {voice} to {name}");
            }
        }
        self.label(keys)
    }
}

pub(super) enum Report {
    Recorded(Vec<i16>),
    Draft(String),
    Played,
}

#[derive(Clone)]
enum Route {
    Local,
    ChatGpt(Arc<SubscriptionSession>, [u8; 32]),
}

impl Route {
    fn matches(&self) -> bool {
        match self {
            Self::Local => true,
            Self::ChatGpt(provider, binding) => provider.login_binding() == Some(*binding),
        }
    }
}

#[derive(Default)]
pub(super) struct Controller {
    job: Option<jobs::Job>,
    cancel: CancellationToken,
    finish: CancellationToken,
    route: Option<Route>,
    operation: Option<LocalOperation>,
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl Controller {
    pub(super) async fn stop(&mut self, view: &mut View) {
        self.cancel.cancel();
        if let Some(job) = self.job.take() {
            let _ = job.await;
        }
        self.operation = None;
        self.route = None;
        view.voice.state = State::Idle;
        view.voice.pending.clear();
    }

    pub(super) async fn command(&mut self, view: &mut View, args: &str) {
        if matches!(args, "stop" | "off" | "read off") {
            self.stop(view).await;
        }
        let message = view.voice.update(args, &view.keys);
        if args.is_empty() {
            view.transcript.push(("kuru".into(), message));
            view.show_scene = false;
            view.scroll = 0;
        } else if message != view.voice.label(&view.keys) && !(view.linear && args == "off") {
            view.notify(message);
        }
    }

    pub(super) async fn input(
        &mut self,
        view: &mut View,
        event: &TerminalEvent,
        surface: &control::Surface,
        account: Option<&Account>,
    ) -> bool {
        let toggle = view.keys.pressed(KeyAction::Dictate, event);
        if self.operation.is_some()
            && matches!(event, TerminalEvent::Key(k)
            if k.kind == super::KeyEventKind::Repeat && view.keys.matches(KeyAction::Dictate,*k))
        {
            return true;
        }
        let recording = self.operation.is_some();
        if toggle && view.voice.state == State::Recording {
            self.finish.cancel();
            return true;
        }
        if toggle && view.voice.state == State::Recognizing {
            return true;
        }
        let stop_playback = view.voice.claims_cancel(&view.keys, event);
        let interrupt = view.keys.pressed(KeyAction::Interrupt, event)
            || view.keys.pressed(KeyAction::Cancel, event);
        let edit = matches!(event, TerminalEvent::Key(k) if k.kind != super::KeyEventKind::Release)
            || matches!(event, TerminalEvent::Paste(_));
        let leave = matches!(
            event,
            TerminalEvent::FocusLost | TerminalEvent::Resize(0, _) | TerminalEvent::Resize(_, 0)
        );
        if view.voice.state != State::Idle
            && (interrupt
                || leave
                || recording && edit
                || view.keys.pressed(KeyAction::Editor, event))
        {
            self.stop(view).await;
            view.notify("Voice stopped");
            if stop_playback
                || interrupt && !view.busy && !view.modal_input()
                || recording && view.keys.pressed(KeyAction::Send, event)
            {
                return true;
            }
        }
        if !toggle || !view.idle_composer() || !view.focused {
            return false;
        }
        self.stop(view).await;
        let Some(source) = view.voice.source else {
            view.notify("Choose /voice local or /voice chatgpt first");
            return true;
        };
        let Ok(guard) = surface.client.local_operation(false) else {
            view.notify("Wait for the current submission");
            return true;
        };
        self.route = Some(match source {
            Source::Local => Route::Local,
            Source::ChatGpt => {
                let Some(account) = account.filter(|_| view.account.ready()) else {
                    view.notify(SIGN_IN);
                    return true;
                };
                let Some((session, binding)) = account.dictation().await else {
                    view.notify(SIGN_IN);
                    return true;
                };
                Route::ChatGpt(session, binding)
            }
        });
        self.operation = Some(guard);
        self.cancel = CancellationToken::new();
        self.finish = CancellationToken::new();
        view.voice.state = State::Recording;
        true
    }

    pub(super) async fn before_frame(&mut self, view: &mut View) {
        if self.operation.is_some() && (!view.idle_composer() || !view.focused) {
            self.stop(view).await;
            view.notify("Recording discarded");
        }
        if view.voice.state == State::Idle
            && !view.voice.pending.is_empty()
            && view.focused
            && !view.modal_input()
        {
            self.cancel = CancellationToken::new();
            view.voice.state = State::Playing;
        }
    }

    // Only a successfully written frame authorizes starting a device.
    pub(super) async fn after_frame(&mut self, view: &mut View) -> bool {
        if view.voice.state != State::Idle && !view.targets.voice_status {
            self.stop(view).await;
            view.notify("Voice stopped. Widen the terminal to show the audio source");
            return true;
        }
        if self.job.is_some() {
            return false;
        }
        self.job = match view.voice.state {
            State::Recording => Some(jobs::capture(self.cancel.clone(), self.finish.clone())),
            State::Playing => view
                .voice
                .pending
                .pop_front()
                .map(|speech| jobs::play(self.cancel.clone(), speech)),
            State::Idle | State::Recognizing => None,
        };
        false
    }

    pub(super) fn active(&self) -> bool {
        self.job.is_some()
    }

    pub(super) async fn completed(&mut self) -> anyhow::Result<Report> {
        let Some(job) = &mut self.job else {
            return std::future::pending().await;
        };
        job.await.unwrap_or_else(|_| {
            Err(anyhow::anyhow!(
                "Audio stopped. Try again or type a message"
            ))
        })
    }

    pub(super) fn accept(&mut self, view: &mut View, result: anyhow::Result<Report>) {
        self.job = None;
        let route = self
            .route
            .as_ref()
            .filter(|route| route.matches() && view.idle_composer() && view.focused);
        match (result, route) {
            (Ok(Report::Recorded(audio)), Some(route)) => {
                self.job = Some(jobs::transcribe(self.cancel.clone(), route.clone(), audio));
                view.voice.state = State::Recognizing;
                return;
            }
            (Ok(Report::Draft(text)), Some(_)) => {
                view.insert(&text);
            }
            (Ok(Report::Played), _) => {}
            (Ok(_), None) => view.notify("Dictation discarded. Check your sign-in and try again."),
            (Err(error), _) => {
                view.voice.pending.clear();
                view.notify(error.to_string());
            }
        }
        self.operation = None;
        self.route = None;
        view.voice.state = State::Idle;
    }
}
