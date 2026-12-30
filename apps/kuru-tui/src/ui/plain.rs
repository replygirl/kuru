//! Two presentations for the same terminal loop. Only the full-screen
//! presentation constructs a ratatui terminal or queries its cursor.
use super::*;
use kuru_runtime::SpeakingSummary;

mod choices;
mod echo;
mod feed;
#[cfg(test)]
mod tests;

pub(super) enum Display<'a, B: Backend> {
    Screen(&'a mut Terminal<B>),
    Linear(Box<Plain>),
}

impl<'a, B: Backend> Display<'a, B>
where
    B::Error: Send + Sync + 'static,
{
    pub(super) fn new(screen: Option<&'a mut Terminal<B>>, harness: &mut Harness) -> Self {
        match screen {
            Some(terminal) => Self::Screen(terminal),
            None => Self::Linear(Box::new(Plain::new(harness.speaking_summaries()))),
        }
    }

    pub(super) fn clamp(&mut self, view: &mut View) -> Result<()> {
        if let Self::Screen(terminal) = self {
            let size = terminal
                .size()
                .map_err(|error| anyhow::anyhow!("terminal size: {error}"))?;
            render::clamp_scroll(view, size.into());
        }
        Ok(())
    }

    pub(super) fn release(&mut self) -> Result<()> {
        match self {
            Self::Screen(screen) => screen.show_cursor().context("release terminal cursor")?,
            Self::Linear(state) => state.echo.finish(&mut io::stdout())?,
        }
        Ok(())
    }

    pub(super) fn resume(&mut self) -> Result<()> {
        match self {
            Self::Screen(screen) => {
                let area = screen.size().context("size after terminal handoff")?;
                screen
                    .resize(area.into())
                    .context("redraw after terminal handoff")?;
            }
            Self::Linear(state) => state.echo = echo::Echo::open(),
        }
        Ok(())
    }

    pub(super) fn input(&mut self, view: &mut View, event: TerminalEvent) -> Option<TerminalEvent> {
        match self {
            Self::Screen(_) => view.screen_input(event),
            Self::Linear(state) => {
                if let TerminalEvent::Resize(cols, _) = &event {
                    state.echo.columns = usize::from(*cols);
                }
                state.choices.input(view, event)
            }
        }
    }

    pub(super) fn paint(
        &mut self,
        view: &mut View,
        signals: &terminal_integration::Signals<'_>,
        probe: &mut background::Probe,
        notice: Option<&MemoryNotice>,
    ) -> Result<bool> {
        match self {
            Self::Screen(terminal) => {
                let mut targets = std::mem::take(&mut view.targets);
                terminal
                    .draw(|frame| render::draw_with_targets(frame, view, &mut targets))
                    .map_err(|error| anyhow::anyhow!("terminal draw: {error}"))?;
                view.targets = targets;
                Ok(probe.after_frame(&mut io::stdout(), signals.session.as_deref(), view)?)
            }
            Self::Linear(state) => {
                state.present(
                    &mut io::stdout(),
                    view,
                    notice.map(MemoryNotice::text),
                    false,
                )?;
                Ok(false)
            }
        }
    }

    pub(super) fn finish(&mut self, view: &mut View) -> Result<()> {
        match self {
            Self::Screen(terminal) => {
                terminal.draw(|frame| draw(frame, view))?;
            }
            Self::Linear(state) => state.present(&mut io::stdout(), view, None, true)?,
        }
        Ok(())
    }

    pub(super) async fn summary_ready(&mut self) {
        if let Self::Linear(state) = self
            && let Some(summary) = state.summaries.recv().await
        {
            state.next = Some(summary);
            return;
        }
        std::future::pending().await
    }

    // Completion can win the select before delivery. Finish the active
    // turn's transient output while the turn identity is still available.
    pub(super) fn drain_summaries(&mut self, view: &View) -> Result<()> {
        if let Self::Linear(state) = self {
            let mut lines = String::new();
            state.append_summaries(view, &mut lines);
            if !lines.is_empty() {
                state.echo.print(&mut io::stdout(), &lines, None)?;
            }
        }
        Ok(())
    }
}

pub(super) struct Plain {
    feed: feed::Feed,
    choices: choices::Choices,
    echo: echo::Echo,
    summaries: mpsc::Receiver<SpeakingSummary>,
    next: Option<SpeakingSummary>,
}

impl Plain {
    fn new(summaries: mpsc::Receiver<SpeakingSummary>) -> Self {
        Self {
            feed: Default::default(),
            choices: Default::default(),
            echo: echo::Echo::open(),
            summaries,
            next: None,
        }
    }

    fn append_summaries(&mut self, view: &View, lines: &mut String) {
        while let Some(summary) = self.next.take().or_else(|| self.summaries.try_recv().ok()) {
            if view.active_operation_id.as_deref() == Some(&summary.turn_id) {
                let actor = view.actor_name(&summary.actor);
                let limit = if summary.truncated {
                    " (earlier text omitted)"
                } else {
                    ""
                };
                line(
                    lines,
                    &format!("{actor} thinking summary{limit}"),
                    &summary.text,
                );
            }
        }
    }

    fn present(
        &mut self,
        output: &mut impl io::Write,
        view: &mut View,
        notice: Option<&str>,
        closing: bool,
    ) -> io::Result<()> {
        let mut lines = String::new();
        let mut targets = pointer::Targets::default();
        self.append_summaries(view, &mut lines);
        self.feed.append(view, notice, &mut targets, &mut lines);
        let prompt = if closing {
            None
        } else {
            Some(self.choices.prompt(view, &mut targets, &mut lines))
        };
        self.echo.print(output, &lines, prompt)?;
        // The linear feed writes the whole voice indicator, wrapping as needed.
        targets.voice_status = view.voice.shows_activity(usize::MAX);
        // A failed write never arms a decision.
        view.targets = targets;
        Ok(())
    }
}

// Label arbitrary content. Only local code can start a menu choice in
// column one. Strip terminal controls and visually deceptive overrides.
fn line(lines: &mut String, label: &str, value: &str) {
    literal(lines, label);
    if !label.is_empty() && !value.is_empty() {
        lines.push_str(": ");
    }
    for (index, row) in value.split('\n').enumerate() {
        if index > 0 {
            lines.push_str("\r\n  ");
        }
        literal(lines, row);
    }
    lines.push_str("\r\n");
}

fn literal(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '\t' => out.push_str("  "),
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{2028}' | '\u{2029}' => {
                out.extend(ch.escape_default())
            }
            ch if ch.is_control() => {}
            _ => out.push(ch),
        }
    }
}
