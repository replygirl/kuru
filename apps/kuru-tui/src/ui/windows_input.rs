//! Windows terminal events, with Alt-code characters reported as presses.
//!
//! crossterm's `EventStream` reads console records on its own thread, so
//! nothing could look at one first. Here only `poll_next` reads them, and the
//! thread just waits. Remove this with `kuru_platform`'s `console_input`,
//! under the condition given there, and use `EventStream` again.

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use futures::Stream;
use kuru_platform::windows::console_input::{ConsoleInput, NextRecord};
use std::{
    io,
    pin::Pin,
    sync::{Arc, mpsc},
    task::{Context, Poll, ready},
    thread::JoinHandle,
    time::Duration,
};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

pub(super) struct Events {
    console: Arc<ConsoleInput>,
    /// Each request makes the thread wait for input once and report back.
    requests: Option<mpsc::Sender<()>>,
    reports: UnboundedReceiver<io::Result<bool>>,
    waiting: bool,
    thread: Option<JoinHandle<()>>,
}

impl Events {
    pub(super) fn open() -> io::Result<Self> {
        let console = Arc::new(ConsoleInput::open()?);
        let (requests, requested) = mpsc::channel();
        let (report, reports) = unbounded_channel();
        let thread = std::thread::Builder::new()
            .name("kuru-console-input".into())
            .spawn({
                let console = Arc::clone(&console);
                move || {
                    while requested.recv().is_ok() && report.send(console.wait()).is_ok() {}
                }
            })?;
        Ok(Self {
            console,
            requests: Some(requests),
            reports,
            waiting: false,
            thread: Some(thread),
        })
    }

    /// Read records until one is an event or none is waiting. Like
    /// `EventStream`, this makes short console calls that never wait.
    fn read(&self) -> io::Result<Option<Event>> {
        loop {
            let record = self.console.peek()?;
            if record == NextRecord::Empty {
                return Ok(None);
            }
            // With no timeout, crossterm 0.29.0 reads exactly this record.
            if event::poll(Duration::ZERO)? {
                return Ok(Some(typed(record, event::read()?)));
            }
        }
    }
}

/// An Alt code has no press of its own: the console sends its character once.
fn typed(record: NextRecord, mut event: Event) -> Event {
    if record == NextRecord::AltCode
        && let Event::Key(key) = &mut event
        && matches!(key.code, KeyCode::Char(_))
    {
        key.kind = KeyEventKind::Press;
    }
    event
}

impl Stream for Events {
    type Item = io::Result<Event>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        loop {
            if self.waiting {
                let report = ready!(self.reports.poll_recv(context));
                self.waiting = false;
                match report {
                    Some(Ok(true)) => {}
                    Some(Ok(false)) | None => return Poll::Ready(None),
                    Some(Err(error)) => return Poll::Ready(Some(Err(error))),
                }
            }
            if let Some(event) = self.read().transpose() {
                return Poll::Ready(Some(event));
            }
            self.waiting = self
                .requests
                .as_ref()
                .is_some_and(|requests| requests.send(()).is_ok());
            if !self.waiting {
                return Poll::Ready(None);
            }
        }
    }
}

impl Drop for Events {
    fn drop(&mut self) {
        self.requests = None;
        // A stopped wait returns at once. If it cannot be stopped, leave the
        // thread waiting: it never reads input.
        if self.console.stop().is_ok()
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
    }
}
