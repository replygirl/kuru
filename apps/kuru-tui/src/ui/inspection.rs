//! Values for the private inspection overlay. Neither a selected record nor
//! its continuation travels through the composer, transcript or recall.
use super::*;
use kuru_memory::MessageCursor;
use kuru_runtime::{
    OlderActivity, RelationshipContent, RelationshipProposer, RelationshipStream, StateReport,
};

mod dreams;
mod profile;
mod search;
mod versions;
mod workers;

const PAGE: usize = 24;

// Both presentations use the same available actions and confirmation
// wording for the selected private record. No command or record contents
// travel through this list.
#[derive(Default)]
pub(super) struct Guide {
    pub(super) question: &'static str,
    pub(super) actions: Vec<(KeyAction, &'static str, &'static str)>,
}

impl Guide {
    fn add(&mut self, action: KeyAction, usual: &'static str, label: &'static str) {
        self.actions.push((action, usual, label));
    }

    fn close(&mut self) {
        self.add(KeyAction::ReviewClose, "Esc", "close");
    }
}

#[derive(Clone, Debug)]
pub(super) enum Request {
    Dream(dreams::Action),
    Profile(profile::Action),
    Search(Box<search::Page>),
    Workers(Box<workers::Page>),
    Versions(Box<versions::Action>),
    Activity(String, Option<Arc<OlderActivity>>),
    Timeline(String, Option<MessageCursor>),
    BackToIdentity(String),
    Rows(String, RelationshipStream, Option<MessageCursor>),
}

#[derive(Clone, Debug)]
enum Screen {
    Live,
    Versions(Box<versions::Page>),
    Dreams(dreams::Page),
    Profile(profile::Page),
    Search(Box<search::Page>),
    Workers(Box<workers::Page>),
    Parts,
    Timeline {
        parent: &'static str,
        identity: String,
    },
    Relationships,
    Relationship(String),
    Unavailable,
}

#[derive(Clone, Debug)]
pub(super) struct Row {
    pub(super) label: String,
    pub(super) detail: String,
    id: Option<String>,
}

impl Row {
    fn new(label: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            detail: detail.into(),
            id: None,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Panel {
    screen: Screen,
    pub(super) title: &'static str,
    pub(super) context: String,
    pub(super) rows: Vec<Row>,
    pub(super) selected: usize,
    pub(super) offset: usize,
    pub(super) notice: String,
    pub(super) request: Option<Request>,
    older: Option<Request>,
}

impl std::fmt::Debug for Panel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Private records are for the foreground view only.
        f.debug_struct("Panel")
            .field("title", &self.title)
            .field("rows", &self.rows.len())
            .finish_non_exhaustive()
    }
}

fn reported_at(milliseconds: u64) -> String {
    let seconds = milliseconds / 1000;
    let today = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86400;
    let day = match today.checked_sub(seconds / 86400) {
        Some(0) => "Today".into(),
        Some(1) => "Yesterday".into(),
        Some(days) => format!("{days} days ago"),
        None => "Future date".into(),
    };
    format!(
        "{day} {:02}:{:02}:{:02} UTC",
        (seconds / 3600) % 24,
        (seconds / 60) % 60,
        seconds % 60
    )
}

fn report(state: Option<&StateReport>) -> String {
    state.map_or_else(
        || "Modeled state · not reported".into(),
        |s| {
            format!(
                "Last modeled state · activation {:.2}\n{}",
                s.activation, s.note
            )
        },
    )
}

/// A refused search says what to change. Other errors can hold private detail.
fn unavailable(error: &anyhow::Error) -> String {
    match error.downcast_ref::<kuru_memory::SearchRefusal>() {
        Some(reason) => format!("Nothing was searched: {reason}."),
        None => "Could not read this selection or page. Reopen to check the current record.".into(),
    }
}

#[test]
fn a_refused_search_names_its_reason_and_a_failed_read_does_not() {
    let refused = unavailable(&kuru_memory::SearchRefusal::Terms.into());
    assert!(refused.contains("1 to 16 distinct terms"), "{refused}");
    let failed = unavailable(&anyhow::anyhow!("PRIVATE_PATH is missing"));
    assert!(!failed.contains("PRIVATE_PATH") && failed.contains("Reopen"));
}

fn selected_text(selected: bool) -> &'static str {
    if selected { " · focused" } else { "" }
}

impl Panel {
    fn new(screen: Screen, title: &'static str, context: String) -> Self {
        Self {
            screen,
            title,
            context,
            rows: vec![],
            selected: 0,
            offset: 0,
            notice: String::new(),
            request: None,
            older: None,
        }
    }

    pub(super) async fn open(
        harness: &mut Harness,
        command: commands::CommandRequest<'_>,
        request: Option<Request>,
        cancellation: &CancellationToken,
    ) -> Self {
        Self::read(harness, command, request, cancellation)
            .await
            .unwrap_or_else(|error| {
                let mut panel =
                    Self::new(Screen::Unavailable, "Inspection unavailable", String::new());
                panel.notice = unavailable(&error);
                panel
            })
    }

    async fn read(
        harness: &mut Harness,
        command: commands::CommandRequest<'_>,
        request: Option<Request>,
        cancellation: &CancellationToken,
    ) -> Result<Self> {
        match request {
            Some(Request::Workers(page)) => {
                ensure!(command.id == CommandId::Workers, "worker selection changed");
                Box::pin(workers::open(harness, Some(page), cancellation)).await
            }
            None if command.id == CommandId::Workers => {
                if !command.args.is_empty() {
                    let mut panel =
                        Self::new(Screen::Unavailable, "Private workers", String::new());
                    panel.notice = "Use /workers without arguments".into();
                    return Ok(panel);
                }
                Box::pin(workers::open(harness, None, cancellation)).await
            }
            Some(Request::Search(page)) => {
                Box::pin(search::open(harness, "", Some(page), cancellation)).await
            }
            None if command.id == CommandId::Search => {
                Box::pin(search::open(harness, command.args, None, cancellation)).await
            }
            Some(Request::Profile(action)) => {
                profile::open(harness, Some(action), cancellation).await
            }
            None if command.id == CommandId::Personal => {
                profile::open(harness, None, cancellation).await
            }
            Some(Request::Versions(_)) => anyhow::bail!("revision selection outside history"),
            Some(Request::Dream(action)) => action.run(harness, cancellation).await,
            None if matches!(command.id, CommandId::Dreams | CommandId::UndoDream) => {
                dreams::Action::open(harness, command, cancellation).await
            }
            Some(Request::Timeline(id, cursor)) => {
                let page = harness.state_timeline(&id, cursor, PAGE).await?;
                let parent = if command.id == CommandId::Parts {
                    "/parts"
                } else {
                    "/relationships"
                };
                let mut panel = Self::new(
                    Screen::Timeline {
                        parent,
                        identity: id.clone(),
                    },
                    "State timeline",
                    id.clone(),
                );
                panel.older = page.next.map(|cursor| Request::Timeline(id, Some(cursor)));
                if page.snapshot.historical {
                    panel.notice = "Showing an earlier revision".into();
                } else if page.rows.is_empty() {
                    panel.notice = "No recorded state reports".into();
                }
                for entry in page.rows {
                    let row = entry.record;
                    let source = match row.source {
                        kuru_memory::ReportSource::Turn(id) => format!("Turn {id}"),
                        kuru_memory::ReportSource::Operation(id) => format!("Operation {id}"),
                    };
                    let time = reported_at(row.recorded_at_unix_ms);
                    panel.rows.push(Row::new(
                        format!("{:.0}% · {time}", row.report.activation * 100.0),
                        format!(
                            "Modeled state · {:.2}\n{time} · #{}\nSession {}\n{source}\n\n{}",
                            row.report.activation, entry.sequence, row.session_id, row.report.note
                        ),
                    ));
                }
                Ok(panel)
            }
            Some(Request::Activity(id, cursor)) => {
                let page = match cursor {
                    Some(cursor) => {
                        Arc::into_inner(cursor)
                            .context("activity page still in use")?
                            .read()
                            .await?
                    }
                    None => harness.relationship_activity(&id).await?,
                };
                let mut panel = Self::new(
                    Screen::Relationship(id.clone()),
                    "Relationship activity",
                    id.clone(),
                );
                panel.older = page
                    .next
                    .map(|next| Request::Activity(id, Some(Arc::new(next))));
                if page.formation_missing {
                    panel.notice = "Formation not recorded".into();
                }
                for event in page.rows {
                    let action = if event.formed { "Formed" } else { "Activated" };
                    let (who, source) = match event.proposer {
                        RelationshipProposer::User => ("user", "User".into()),
                        RelationshipProposer::Peer(sender) => ("peer", format!("Peer {sender}")),
                        RelationshipProposer::Mode => ("mode", "Mode rule".into()),
                    };
                    let turn = event
                        .turn
                        .as_ref()
                        .map_or_else(|| "Outside a turn".into(), |id| format!("Turn {id}"));
                    let reference = event.turn.as_deref().unwrap_or(&event.session);
                    panel.rows.push(Row::new(
                        format!("{action} · {who} · {reference}"),
                        format!("Proposed by {source}\nSession {}\n{turn}", event.session),
                    ));
                }
                Ok(panel)
            }
            Some(Request::Rows(id, stream, cursor)) => {
                let page = harness.relationship_page(&id, stream, cursor, PAGE).await?;
                let title = match stream {
                    RelationshipStream::History => "Relationship history",
                    RelationshipStream::Notes => "Relationship notes",
                };
                let mut panel = Self::new(Screen::Relationship(id.clone()), title, id.clone());
                panel.older = page.next.map(|next| Request::Rows(id, stream, Some(next)));
                if page.snapshot.historical {
                    panel.notice = "Earlier revision · new writes are outside this page".into();
                }
                for row in page.rows {
                    let (kind, text) = match row.content {
                        RelationshipContent::Note(text) => ("Note", Some(text)),
                        RelationshipContent::MatchesPublicAnswer(text) => {
                            ("Matches public answer", Some(text))
                        }
                        RelationshipContent::PrivateInput => ("Private input", None),
                        RelationshipContent::OutsideInput(client) => (
                            "Outside MCP input",
                            Some(format!("Client {client:?} · Private content withheld")),
                        ),
                        RelationshipContent::PrivateReply => ("Private reply", None),
                        RelationshipContent::ToolRequest => ("Tool request", None),
                        RelationshipContent::ToolReceipt => ("Tool receipt", None),
                        RelationshipContent::Withheld => ("Private record", None),
                    };
                    let session = row.session.as_deref().unwrap_or("not recorded");
                    let body = text.as_deref().unwrap_or("Private content withheld");
                    panel.rows.push(Row::new(
                        format!("#{} · {kind}", row.id.sequence),
                        format!("Session {session}\n\n{body}"),
                    ));
                }
                Ok(panel)
            }
            None | Some(Request::BackToIdentity(_)) => {
                let selected = match &request {
                    Some(Request::BackToIdentity(id)) => Some(id.as_str()),
                    _ => (!command.args.is_empty()).then_some(command.args),
                };
                let pool = harness.pool_review().await?;
                let context = format!("{} · session {}", pool.mode, pool.session);
                if command.id == CommandId::Parts {
                    ensure!(command.args.is_empty(), "parts takes no arguments");
                    let mut panel = Self::new(Screen::Parts, "Parts", context);
                    for peer in pool.parts {
                        let activity = if !peer.active {
                            "Archived"
                        } else if !peer.available {
                            "Unavailable"
                        } else {
                            "Idle"
                        };
                        let roster = if peer.active { "Active" } else { "Archived" };
                        let focus = selected_text(peer.focused);
                        let mut row = Row::new(
                            format!("{} · {roster}", peer.name),
                            format!(
                                "Role · {}\nActivity · {activity}{focus}\nID {}\n\n{}",
                                peer.role,
                                peer.id,
                                report(peer.report.as_ref())
                            ),
                        );
                        row.id = Some(peer.id);
                        panel.rows.push(row);
                    }
                    return panel.with_selection(selected);
                }
                let mut panel = Self::new(Screen::Relationships, "Relationships", context);
                for link in pool.relationships {
                    let relation = link.relation;
                    let status = if link.live { "Live" } else { "Inactive" };
                    let mut names = Vec::new();
                    let mut members = Vec::new();
                    for id in relation.members {
                        let member = pool
                            .parts
                            .iter()
                            .find(|p| p.id == id)
                            .context("missing member")?;
                        names.push(member.name.as_str());
                        members.push(format!("{} · {id}", member.name));
                    }
                    let mut row = Row::new(
                        format!("{} · {}", relation.kind, names.join(" + ")),
                        format!(
                            "{status}{}\nID {}\n\nMembers\n{}\n\n{}",
                            selected_text(link.focused),
                            relation.id,
                            members.join("\n"),
                            report(link.report.as_ref())
                        ),
                    );
                    row.id = Some(relation.id);
                    panel.rows.push(row);
                }
                panel.with_selection(selected)
            }
        }
    }

    fn with_selection(mut self, selected: Option<&str>) -> Result<Self> {
        if let Some(id) = selected {
            self.selected = self
                .rows
                .iter()
                .position(|row| row.id.as_deref() == Some(id))
                .context("unknown identity")?;
        }
        Ok(self)
    }

    #[cfg(test)]
    pub(super) fn help(&self) -> String {
        self.help_for(&crate::ui::Keys::default())
    }

    pub(super) fn confirmation(&self) -> Option<KeyAction> {
        match &self.screen {
            Screen::Dreams(page) if page.confirming() => Some(KeyAction::ReviewConfirm),
            Screen::Dreams(dreams::Page::Candidate { review, .. }) if review.proposed.is_some() => {
                Some(KeyAction::AcceptDream)
            }
            Screen::Versions(page) if page.confirming() => Some(KeyAction::ReviewConfirm),
            Screen::Profile(page) if page.confirming => Some(KeyAction::ReviewConfirm),
            _ => None,
        }
    }

    pub(super) fn help_for(&self, keys: &crate::ui::Keys) -> String {
        let guide = self.guide();
        let mut text = guide.question.to_owned();
        for (i, (action, usual, label)) in guide.actions.into_iter().enumerate() {
            if i > 0 {
                text.push_str(
                    if matches!(self.screen, Screen::Relationships)
                        && !self.rows.is_empty()
                        && !matches!(action, KeyAction::ReviewNextPage | KeyAction::ReviewClose)
                    {
                        "  "
                    } else {
                        " · "
                    },
                );
            }
            match action {
                KeyAction::ReviewPrevious => {
                    text.push_str(&keys.pair(action, KeyAction::ReviewNext, usual))
                }
                KeyAction::ReviewPageUp => {
                    text.push_str(&keys.pair(action, KeyAction::ReviewPageDown, usual))
                }
                _ => text.push_str(keys.hint(action, usual)),
            }
            text.push(' ');
            text.push_str(label);
        }
        text
    }

    pub(super) fn guide(&self) -> Guide {
        use KeyAction::*;
        let mut g = Guide::default();
        match &self.screen {
            Screen::Live | Screen::Unavailable => {}
            Screen::Versions(page) => return page.guide(self.selected),
            Screen::Dreams(page) => return page.guide(self),
            Screen::Profile(page) => return page.guide(self.selected),
            Screen::Search(page) => return page.guide(),
            Screen::Workers(page) => return page.guide(),
            Screen::Parts => {
                g.add(ReviewSwitch, "Tab", "relationships");
                g.add(ReviewTimeline, "t", "states");
                g.add(ReviewDreams, "d", "dreams");
            }
            Screen::Timeline { .. } => g.add(ReviewBack, "←", "list"),
            Screen::Relationships | Screen::Relationship(_) => {
                let list = matches!(self.screen, Screen::Relationships);
                if list {
                    g.add(ReviewSwitch, "Tab", "parts");
                    if !self.rows.is_empty() {
                        g.add(ReviewTimeline, "t", "states");
                    }
                } else {
                    g.add(ReviewBack, "←", "list");
                }
                if !list || !self.rows.is_empty() {
                    g.add(ReviewActivity, "a", "activity");
                    g.add(ReviewHistory, "h", "history");
                    g.add(ReviewNotes, "n", "notes");
                }
                if list {
                    g.add(ReviewDreams, "d", "dreams");
                }
            }
        }
        if self.older.is_some() {
            g.add(ReviewNextPage, "→", "older");
        }
        g.close();
        g
    }
    fn select(&mut self, index: usize) {
        self.selected = index.min(self.rows.len().saturating_sub(1));
        self.offset = 0;
    }

    fn key(&mut self, key: KeyEvent) -> Option<String> {
        if !key.modifiers.is_empty() {
            return None;
        }
        if let Screen::Workers(page) = &self.screen
            && matches!(key.code, KeyCode::Enter | KeyCode::Left | KeyCode::Right)
        {
            if key.kind == KeyEventKind::Press {
                self.request = page.key(key.code, self.selected);
            }
            return self.request.as_ref().map(|_| "/workers".into());
        }
        if let Screen::Search(page) = &mut self.screen
            && matches!(key.code, KeyCode::Enter | KeyCode::Left | KeyCode::Right)
        {
            if key.kind == KeyEventKind::Press {
                self.request = page.select(key.code, self.selected, &self.rows);
            }
            return self.request.as_ref().map(|_| "/search".into());
        }
        if let Screen::Profile(page) = &mut self.screen {
            match key.code {
                KeyCode::PageUp | KeyCode::PageDown => {}
                KeyCode::Up | KeyCode::Down | KeyCode::Home | KeyCode::End if !page.confirming => {}
                _ => {
                    if key.kind == KeyEventKind::Press {
                        self.request = page.key(key.code, self.selected).map(Request::Profile);
                    }
                    return self.request.as_ref().map(|_| "/personal profile".into());
                }
            }
        }
        if let Screen::Versions(page) = &mut self.screen {
            match key.code {
                KeyCode::PageUp | KeyCode::PageDown => {}
                KeyCode::Up | KeyCode::Down | KeyCode::Home | KeyCode::End
                    if !page.confirming() => {}
                _ => {
                    if key.kind == KeyEventKind::Press {
                        self.request = page
                            .key(
                                key.code,
                                self.selected,
                                &mut self.rows,
                                &mut self.context,
                                &mut self.notice,
                            )
                            .map(|action| Request::Versions(Box::new(action)));
                    }
                    return self.request.as_ref().map(|_| "/memory-history".into());
                }
            }
        }
        if let Screen::Dreams(page) = &mut self.screen {
            match key.code {
                KeyCode::PageUp | KeyCode::PageDown => {}
                KeyCode::Right if !page.confirming() => {
                    self.request = self.older.take();
                    return self.request.as_ref().map(|_| "/dreams".into());
                }
                KeyCode::Up | KeyCode::Down | KeyCode::Home | KeyCode::End
                    if !page.confirming() => {}
                _ => {
                    if key.kind == KeyEventKind::Press {
                        let row = self.rows.get(self.selected);
                        self.request = page.key(key.code, self.selected, row).map(Request::Dream);
                    }
                    return self.request.as_ref().map(|_| "/dreams".into());
                }
            }
        }
        if let Screen::Timeline {
            parent,
            ref identity,
        } = self.screen
        {
            match key.code {
                KeyCode::Left | KeyCode::Tab => {
                    self.request = Some(Request::BackToIdentity(identity.clone()));
                    return Some(parent.into());
                }
                KeyCode::Right => {
                    self.request = self.older.take();
                    return self.request.as_ref().map(|_| parent.into());
                }
                _ => {}
            }
        }
        let id = match &self.screen {
            Screen::Relationships => self.rows.get(self.selected).and_then(|row| row.id.clone()),
            Screen::Relationship(id) => Some(id.clone()),
            _ => None,
        };
        match key.code {
            KeyCode::Up => self.select(self.selected.saturating_sub(1)),
            KeyCode::Down => self.select(self.selected + 1),
            KeyCode::Home => self.select(0),
            KeyCode::End => self.select(self.rows.len()),
            KeyCode::PageUp => self.offset = self.offset.saturating_sub(5),
            KeyCode::PageDown => self.offset = self.offset.saturating_add(5),
            KeyCode::Tab if matches!(self.screen, Screen::Parts) => {
                return Some("/relationships".into());
            }
            KeyCode::Char('d') if matches!(self.screen, Screen::Parts | Screen::Relationships) => {
                return Some("/dreams".into());
            }
            KeyCode::Char('t') if matches!(self.screen, Screen::Parts | Screen::Relationships) => {
                let identity = self.rows.get(self.selected)?.id.clone()?;
                self.request = Some(Request::Timeline(identity, None));
                return Some(
                    if matches!(self.screen, Screen::Parts) {
                        "/parts"
                    } else {
                        "/relationships"
                    }
                    .into(),
                );
            }
            KeyCode::Tab if matches!(self.screen, Screen::Relationships) => {
                return Some("/parts".into());
            }
            KeyCode::Left | KeyCode::Tab if matches!(self.screen, Screen::Relationship(_)) => {
                return Some(format!("/relationships {}", id?));
            }
            KeyCode::Enter | KeyCode::Char('a') => {
                self.request = Some(Request::Activity(id?, None))
            }
            KeyCode::Char('h') => {
                self.request = Some(Request::Rows(id?, RelationshipStream::History, None))
            }
            KeyCode::Char('n') => {
                self.request = Some(Request::Rows(id?, RelationshipStream::Notes, None))
            }
            KeyCode::Right => self.request = self.older.take(),
            _ => {}
        }
        self.request.as_ref().map(|_| "/relationships".into())
    }

    pub(super) fn is_roster(&self) -> bool {
        matches!(self.screen, Screen::Parts | Screen::Live)
    }

    pub(super) fn part_index(&self, view: &View, index: usize) -> Option<usize> {
        let row = self.rows.get(index)?;
        match self.screen {
            Screen::Parts => {
                let member = row.id.as_ref()?;
                view.parts.iter().position(|(id, _)| id == member)
            }
            Screen::Live
                if view
                    .parts
                    .get(index)
                    .is_some_and(|(_, label)| label == &row.label) =>
            {
                Some(index)
            }
            _ => None,
        }
    }

    pub(super) fn roster_changed(&self) -> bool {
        matches!(&self.screen, Screen::Dreams(page) if page.roster_changed())
    }
}

impl View {
    pub(super) fn review_key(&mut self, key: KeyEvent) -> Option<String> {
        use super::KeyContext;
        let context = match self.review.as_ref()?.screen {
            Screen::Dreams(_) => KeyContext::Dreams,
            Screen::Profile(_) => KeyContext::Profile,
            Screen::Versions(_) => KeyContext::Versions,
            _ => KeyContext::Roster,
        };
        let key = self.keys.widget(&[KeyContext::Review, context], key)?;
        if key.code == KeyCode::Esc
            && self.review.as_ref()?.confirmation() != Some(KeyAction::ReviewConfirm)
        {
            self.review = None;
            if !self.busy {
                self.status = "Ready".into();
            }
            return None;
        }
        let panel = self.review.as_mut()?;
        panel.offset = self.targets.scroll;
        panel.key(key)
    }

    pub(super) fn open_busy_roster(&mut self) {
        let mut panel = Panel::new(Screen::Live, "Active roster", "Turn in progress".into());
        for (id, name) in &self.parts {
            let activity = self.part_activity.get(id).map_or("idle", String::as_str);
            panel
                .rows
                .push(Row::new(name, format!("Activity · {activity}\nID {id}")));
        }
        self.review = Some(Box::new(panel));
    }

    pub(super) fn close_busy_roster(&mut self) {
        if self
            .review
            .as_ref()
            .is_some_and(|p| matches!(p.screen, Screen::Live))
        {
            self.review = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    fn key(view: &mut View, code: KeyCode) -> Option<String> {
        view.key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    pub(super) fn frame(view: &mut View, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let mut targets = pointer::Targets::default();
        terminal
            .draw(|frame| render::draw_with_targets(frame, view, &mut targets))
            .unwrap();
        view.targets = targets;
        terminal
            .backend()
            .buffer()
            .content
            .chunks(width as usize)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn busy_roster_yields_to_approval_and_preserves_drafts_and_queue() {
        let mut view = crate::ui::tests::fixture();
        view.begin_operation();
        view.insert("/parts");
        assert_eq!(key(&mut view, KeyCode::Enter).as_deref(), Some("/parts"));
        view.open_busy_roster();
        for (width, height) in [(80, 24), (144, 48)] {
            let screen = frame(&mut view, width, height);
            for label in [
                "Active roster",
                "Activity",
                "Self",
                "Planner",
                "Guardian",
                "/parts",
            ] {
                assert!(screen.contains(label), "{screen}");
            }
            assert!(!screen.contains("Ctrl+P"));
        }
        view.terminal_event(TerminalEvent::Paste("untouched".into()));
        assert_eq!(view.input, "");
        assert!(key(&mut view, KeyCode::Tab).is_none());
        view.close_busy_roster();
        assert!(view.review.is_none());
        view.insert("/units archive Planner");
        assert!(key(&mut view, KeyCode::Enter).is_none());
        assert_eq!(view.input, "/units archive Planner");
        assert_eq!(view.queue.len(), 0);
        view = crate::ui::tests::fixture();
        view.begin_operation();
        view.insert("/relationships");
        assert!(key(&mut view, KeyCode::Enter).is_none());
        assert_eq!(view.input, "/relationships");
        assert!(view.notice.is_some());
        assert_eq!(view.queue.len(), 0);
        view.open_busy_roster();
        key(&mut view, KeyCode::Esc);
        assert!(view.review.is_none());
        assert_eq!(key(&mut view, KeyCode::Esc).as_deref(), Some("/cancel"));
    }

    #[test]
    fn private_panel_clamps_pages_and_leaves_the_editor_and_transcript_alone() {
        let mut view = crate::ui::tests::fixture();
        view.insert("keep this");
        view.cursor = 3;
        let mut panel = Panel::new(Screen::Parts, "Parts", "ifs".into());
        panel.rows.push(Row::new(
            "Observer · Archived",
            "Modeled state · not reported",
        ));
        panel.rows.push(Row::new(
            "Detail",
            format!("bad\u{1b}[m\n{}end", "文\n".repeat(24)),
        ));
        view.review = Some(Box::new(panel));
        let first = frame(&mut view, 80, 24);
        assert!(first.contains("Archived") && first.contains("not reported"));
        key(&mut view, KeyCode::End);
        let detail = frame(&mut view, 120, 36);
        assert!(detail.contains("bad�[m") && !detail.contains('\u{1b}'));
        for _ in 0..8 {
            key(&mut view, KeyCode::PageDown);
            frame(&mut view, 60, 15);
        }
        assert!(frame(&mut view, 60, 15).contains("end"));
        key(&mut view, KeyCode::PageUp);
        assert!(!frame(&mut view, 60, 15).contains("end"));
        key(&mut view, KeyCode::Home);
        key(&mut view, KeyCode::Up);
        assert_eq!(view.review.as_ref().unwrap().selected, 0);
        for (columns, rows) in [(1, 1), (10, 3), (40, 7), (80, 24), (120, 36)] {
            assert!(!frame(&mut view, columns, rows).contains("keep this"));
        }
        key(&mut view, KeyCode::Esc);
        assert_eq!(view.input, "keep this");
        assert_eq!(view.cursor, 3);
        assert!(view.transcript.is_empty());
    }
}
