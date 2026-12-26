//! Private form state lives only for the active terminal and call. Neither
//! the composer's draft nor an attached client's reviews are reused here.
use std::sync::Arc;

use futures::future::BoxFuture;
use kuru_connectors::questions::{Answer, Input, MAX_ANSWER_BYTES, Question, Request, Sender};
use tokio::sync::{mpsc, oneshot};

use super::{KeyCode, KeyEventKind, KeyModifiers, TerminalEvent, View};

#[derive(Default)]
pub(super) struct Channel {
    requests: Option<mpsc::Receiver<Request>>,
    pending: Option<oneshot::Sender<Answer>>,
    selection: Option<kuru_runtime::CancellationToken>,
    public_reply: bool,
    /// An accepted link. The server gets its answer once the launcher settles.
    opening: Option<(
        BoxFuture<'static, anyhow::Result<()>>,
        oneshot::Sender<Answer>,
    )>,
}

/// What the terminal loop shows next for a private question.
pub(super) enum Next {
    Ask(Request),
    /// The call no longer waits for the question on screen, or for any other.
    Settled,
    Opened(anyhow::Result<()>),
}

#[derive(Clone)]
pub(super) struct Prompt {
    pub question: Arc<Question>,
    pub edits: Vec<String>,
    pub active: usize,
    /// None shows the page holding the field being edited.
    pub page: Option<usize>,
    /// Leading pages already completed on screen. Moving to a field can jump
    /// over a page, and consent needs every one of them.
    pub read: usize,
    pub notice: Option<String>,
}

impl std::fmt::Debug for Prompt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Private question")
    }
}

impl Channel {
    pub fn start(&mut self, selection: Option<kuru_runtime::CancellationToken>) -> Sender {
        let (sender, requests) = mpsc::channel(1);
        self.requests = Some(requests);
        self.selection = selection;
        sender
    }

    pub fn enabled(&self) -> bool {
        self.requests.is_some()
    }

    /// The loop drops this wait for every other wake, so all progress stays
    /// in the channel.
    pub async fn next(&mut self) -> Next {
        if let Some((launcher, _)) = &mut self.opening {
            let opened = launcher.await;
            if let Some((_, reply)) = self.opening.take() {
                let _ = reply.send(match opened {
                    Ok(()) => Answer::Accept(Vec::new()),
                    Err(_) => Answer::Cancel,
                });
            }
            return Next::Opened(opened);
        }
        if let Some(pending) = &mut self.pending {
            pending.closed().await;
            return Next::Settled;
        }
        match &mut self.requests {
            Some(requests) => requests.recv().await.map_or(Next::Settled, Next::Ask),
            None => Next::Settled,
        }
    }

    pub fn present(&mut self, view: &mut View, next: Next) {
        let request = match next {
            Next::Ask(request) => Some(request),
            Next::Settled => None,
            Next::Opened(opened) => {
                if opened.is_err() {
                    view.notify("Could not open the browser · request dismissed");
                }
                return;
            }
        };
        view.targets.question = None;
        if let Some(request) = request {
            if view.busy && !request.reply.is_closed() {
                let count = match &request.question.input {
                    Input::Form(fields) => fields.len(),
                    Input::PublicAnswer => 1,
                    Input::Link { .. } => 0,
                };
                view.notification_pending = !view.focused;
                self.pending = Some(request.reply);
                view.question = Some(Box::new(Prompt {
                    question: request.question,
                    edits: vec![String::new(); count],
                    active: 0,
                    page: Some(0),
                    read: 0,
                    notice: None,
                }));
            }
        } else if self.pending.take().is_some() {
            view.question = None;
        } else {
            self.requests = None;
        }
    }

    pub fn close(&mut self, view: &mut View) {
        if self.public_reply {
            // Show only exchanges confirmed on the public turn, even when
            // an interrupt races the submit key.
            view.transcript_navigation.newest_needed = true;
        }
        *self = Self::default();
        view.question = None;
        view.targets.question = None;
    }

    /// Never waits. `open` starts the desktop launcher, which can stay in the
    /// foreground for seconds while the terminal keeps drawing.
    pub fn input<F: Future<Output = anyhow::Result<()>> + Send + 'static>(
        &mut self,
        view: &mut View,
        event: &TerminalEvent,
        open: impl FnOnce(String) -> F,
    ) -> bool {
        let Some(prompt) = &mut view.question else {
            return false;
        };
        let shown = view.targets.question;
        let page = view.targets.question_page;
        if shown.is_some() && page == prompt.read {
            prompt.read += 1;
        }
        match event {
            TerminalEvent::FocusGained | TerminalEvent::FocusLost => return false,
            TerminalEvent::Resize(..) => {
                prompt.page = Some(0);
                prompt.read = 0;
                view.targets.question = None;
                return false;
            }
            TerminalEvent::Key(key)
                if key.code == KeyCode::F(12)
                    || (matches!(key.code, KeyCode::Char('c' | 'q'))
                        && key.modifiers == KeyModifiers::CONTROL) =>
            {
                return false;
            }
            TerminalEvent::Key(key) if key.kind == KeyEventKind::Release => return true,
            _ => {}
        }
        let answer = match event {
            TerminalEvent::Key(key) if key.code == KeyCode::Esc => Answer::Cancel,
            TerminalEvent::Key(key)
                if key.code == KeyCode::Char('d') && key.modifiers == KeyModifiers::CONTROL =>
            {
                Answer::Decline
            }
            TerminalEvent::Key(key)
                if key.code == KeyCode::F(9)
                    && key.kind == KeyEventKind::Press
                    && key.modifiers.is_empty()
                    && shown == Some(true) =>
            {
                if let Err(error) = prompt.question.input.validate(&prompt.edits) {
                    prompt.notice = Some(error.to_string());
                    return true;
                }
                Answer::Accept(std::mem::take(&mut prompt.edits))
            }
            _ => {
                if prompt.edit(event, shown.map(|_| page)) {
                    view.targets.question = None;
                }
                return true;
            }
        };
        if let Some(reply) = self.pending.take()
            && !reply.is_closed()
        {
            let public = matches!(prompt.question.input, Input::PublicAnswer);
            if let Input::Link { url, .. } = &prompt.question.input
                && matches!(answer, Answer::Accept(_))
            {
                self.opening = Some((Box::pin(open(url.clone())), reply));
            } else if !matches!(answer, Answer::Accept(_))
                && let Some(selection) = self.selection.take()
            {
                // The fetch owns cleanup. Keep the unanswered reply until
                // it drops the receiver so a declined input cannot race
                // cancellation and surface as an unrelated transport error.
                selection.cancel();
                self.pending = Some(reply);
            } else if reply.send(answer).is_ok() && public {
                self.public_reply = true;
            }
        }
        view.question = None;
        view.targets.question = None;
        true
    }
}

impl Prompt {
    /// Only a completed frame says which page is on screen.
    fn edit(&mut self, event: &TerminalEvent, shown: Option<usize>) -> bool {
        let n = self.edits.len();
        match event {
            TerminalEvent::Key(key)
                if let Some(page) = shown
                    && matches!(key.code, KeyCode::PageDown | KeyCode::PageUp) =>
            {
                self.page = Some(if key.code == KeyCode::PageDown {
                    page + 1
                } else {
                    page.saturating_sub(1)
                });
                return true;
            }
            _ if n == 0 => return false,
            _ => {}
        }
        let text = &mut self.edits[self.active];
        self.notice = None;
        match event {
            TerminalEvent::Key(key) => match key.code {
                KeyCode::Tab | KeyCode::Enter => self.active = (self.active + 1) % n,
                KeyCode::BackTab => self.active = (self.active + n - 1) % n,
                KeyCode::Backspace => {
                    text.pop();
                }
                KeyCode::Char('u') if key.modifiers == KeyModifiers::CONTROL => text.clear(),
                KeyCode::Char(c)
                    if !c.is_control()
                        && !key
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                        && text.len() + c.len_utf8() <= MAX_ANSWER_BYTES =>
                {
                    text.push(c)
                }
                _ => return false,
            },
            TerminalEvent::Paste(value)
                if value.len() + text.len() <= MAX_ANSWER_BYTES
                    && !value.chars().any(char::is_control) =>
            {
                text.push_str(value)
            }
            _ => return false,
        }
        self.page = None;
        true
    }
}

#[cfg(test)]
mod tests;
