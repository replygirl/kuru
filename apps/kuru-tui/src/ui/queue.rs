//! Local draft contents stay editable until the driver admits their proposal.

use kuru_runtime::control::{Composer, Disposition};
use std::collections::{BTreeMap, VecDeque};
use uuid::Uuid;

use super::{
    KeyAction, KeyCode, Picker, SavedDraft, TerminalEvent, View, commands::BusyAction, composer,
};

// Native Windows console input cannot distinguish a pasted return from
// Enter. Keep it in the draft and require a separate function key there.
#[cfg(windows)]
pub(super) const EXPLICIT_SUBMIT: KeyCode = KeyCode::F(9);
#[cfg(unix)]
pub(super) const EXPLICIT_SUBMIT: KeyCode = KeyCode::Enter;

#[derive(Clone, Debug)]
pub(super) enum Prepared {
    /// The recipient is fixed at submission, before a ticket can wait.
    Review(kuru_connectors::permissions::review::ReviewSource),
    Expanded(String),
    /// The pixels, and the source labels that a returned draft shows again.
    Images(kuru_connectors::images::Attachments, Vec<String>),
}

/// A fresh workspace must never inherit a turn inbox, a pending input
/// ticket, or permission to dispatch anything queued in the old workspace.
pub(super) struct WorkspaceDraft {
    draft: SavedDraft,
    unsent: VecDeque<SavedDraft>,
    omitted_images: bool,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Queue {
    entries: VecDeque<SavedDraft>,
    /// Drafts with tickets form the prefix. If a turn ends before accepting
    /// them, they already precede every explicitly queued submission.
    waiting: usize,
    ids: VecDeque<Uuid>,
    /// A selection remains local. Only its raw draft enters the shared queue.
    prepared: BTreeMap<Uuid, (String, Prepared)>,
    /// The raw draft whose MCP content is being fetched. No turn owns it yet,
    /// so it returns to the composer unless the fetch succeeds.
    pub(super) fetching: Option<String>,
    active: Option<Uuid>,
    pub(super) composer: Option<Composer>,
    /// `/retry` found this submission. It runs before any waiting draft.
    pub(super) retry: Option<kuru_runtime::Submission>,
    accepted: usize,
    selected: usize,
    /// One byte after each entry reserves a newline before the next draft.
    reserved: usize,
}

impl Queue {
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn start(&mut self, turn: Uuid) {
        self.active = Some(turn);
        self.accepted = 0;
    }

    pub(super) fn joining(&self) -> bool {
        self.active.is_some()
    }
    pub(super) fn waiting(&self) -> usize {
        self.waiting
    }
    pub(super) fn settled(&mut self) {
        self.fetching = None;
        self.active = None;
        self.waiting = 0;
    }

    pub(super) fn take_prepared(
        &mut self,
        id: Uuid,
        session: &str,
        draft: &str,
    ) -> Result<Option<Prepared>, ()> {
        let Some((origin, content)) = self.prepared.remove(&id) else {
            return Ok(None);
        };
        let position = self.ids.iter().position(|queued| *queued == id).ok_or(())?;
        if origin != session || self.entries.get(position).ok_or(())?.0 != draft {
            return Err(());
        }
        Ok(Some(content))
    }

    /// The public queue conveys IDs and order. Never render a remote draft.
    pub(super) fn shared_order(&self) -> Option<String> {
        let composer = self.composer.as_ref()?;
        let rows = composer.waiting();
        rows.iter()
            .any(|row| row.sender != composer.owner())
            .then(|| {
                rows.iter()
                    .enumerate()
                    .map(|(i, row)| {
                        let label = if row.sender == composer.owner() {
                            "you".into()
                        } else {
                            row.sender.to_string()[..8].to_owned()
                        };
                        let mark = if row.addition { "+" } else { "" };
                        format!("{mark}{} {label}", i + 1)
                    })
                    .collect::<Vec<_>>()
                    .join(" · ")
            })
    }

    pub(super) fn has_rows(&self) -> bool {
        self.len() > 0
            || self
                .composer
                .as_ref()
                .is_some_and(|c| !c.waiting().is_empty())
    }

    pub(super) fn fits(&self, draft_bytes: usize) -> bool {
        self.reserved.saturating_add(draft_bytes) <= composer::DRAFT_BYTE_LIMIT
    }

    pub(super) fn ticket(&self, index: usize) -> Option<Uuid> {
        self.ids.get(index).copied()
    }

    pub(super) fn current_ticket(&self) -> Option<Uuid> {
        self.ticket(self.selected)
    }

    pub(super) fn select_ticket(&mut self, index: usize, id: Uuid) {
        if self.ticket(index) == Some(id) {
            self.selected = index;
        }
    }

    pub(super) fn selected(&self) -> Option<(usize, &str)> {
        let (text, ..) = self.entries.get(self.selected)?;
        Some((self.selected, text))
    }

    /// Only visit the visible entries, even for a long queue of short messages.
    pub(super) fn previews(&self, count: usize) -> impl Iterator<Item = (usize, &str, bool)> {
        let start = self
            .selected
            .saturating_sub(count / 2)
            .min(self.len().saturating_sub(count));
        (start..(start + count).min(self.len())).map(|index| {
            (
                index + 1,
                self.entries[index].0.as_str(),
                self.selected == index,
            )
        })
    }

    fn push(&mut self, draft: SavedDraft, id: Uuid, addition: bool) {
        self.reserved += draft.0.len() + 1;
        self.selected = if addition { self.waiting } else { self.len() };
        self.entries.insert(self.selected, draft);
        self.ids.insert(self.selected, id);
        self.waiting += usize::from(addition);
    }

    fn withdraw(&self, index: usize) -> bool {
        self.composer
            .as_ref()
            .is_none_or(|input| input.withdraw(self.ids[index]))
    }

    fn has_images(&self, index: usize) -> bool {
        matches!(
            self.ids.get(index).and_then(|id| self.prepared.get(id)),
            Some((_, Prepared::Images(..)))
        )
    }

    fn any_images(&self) -> bool {
        self.prepared
            .values()
            .any(|(_, p)| matches!(p, Prepared::Images(..)))
    }

    fn remove(&mut self, index: usize) -> Option<SavedDraft> {
        let draft = self.entries.remove(index)?;
        if let Some(id) = self.ids.remove(index) {
            self.prepared.remove(&id);
        }
        if index < self.waiting {
            self.waiting -= 1;
        }
        self.reserved -= draft.0.len() + 1;
        if self.selected > index || self.selected == self.len() {
            self.selected = self.selected.saturating_sub(1);
        }
        Some(draft)
    }
}

impl View {
    fn reattach_notice(&self) -> std::borrow::Cow<'static, str> {
        legend!(self.keys,"Text returned to draft · use ", Images => "Alt+I"," to reattach images")
    }

    /// This is the only source of direct shell submissions. Neither the
    /// queue nor a later prompt or slash-command expansion passes here.
    pub(super) fn take_shell_draft(&mut self, event: &TerminalEvent) -> Option<String> {
        let submit = if cfg!(windows) {
            KeyAction::Queue
        } else {
            KeyAction::Send
        };
        if self.keys.pressed(submit, event)
            && self.input.starts_with('!')
            && !self.images.selected()
            && self.idle_composer()
            && !self.input[1..].trim().is_empty()
        {
            self.memory_notice = None;
            return Some(self.take_draft().0);
        }
        None
    }

    pub(super) fn submit_input(&mut self) -> Option<String> {
        self.submit_or_queue(true)
    }

    pub(super) fn submit_or_queue(&mut self, join: bool) -> Option<String> {
        if self.images.loading.is_some() {
            self.notify("Finish the image selection before submitting");
            return None;
        }
        if self.images_for_draft() {
            if self.input.trim().is_empty() {
                self.notify("Type a prompt for your images");
                return None;
            }
            if self.busy
                || self.input.starts_with(['!', '/'])
                || super::mcp_input::selected(&self.input)
            {
                self.notify(legend!(self.keys,"Images need an idle plain prompt · ", Images => "Alt+I"," to remove"));
                return None;
            }
        }
        if self.input.trim().is_empty() {
            return None;
        }
        if let Some(command) = self.input.strip_prefix('!') {
            self.notify(if command.trim().is_empty() {
                "Enter a command after !"
            } else {
                "Shell draft kept · submit when idle to run"
            });
            return None;
        }
        if !self.busy && self.hold_for_login() {
            return None;
        }
        let action = if self.busy {
            self.command_registry.while_busy(&self.input)
        } else {
            BusyAction::Now
        };
        if let BusyAction::Refuse(reason) = action {
            self.notify(reason);
            return None;
        }
        if action == BusyAction::Queue {
            if self.queue.fetching.is_some() || super::mcp_input::selected(&self.input) {
                self.notify("MCP input needs an idle session · draft kept");
                return None;
            }
            let during = self
                .queue
                .active
                .filter(|_| join && !self.input.starts_with('/'));
            self.enqueue(during);
            None
        } else {
            Some(self.take_draft().0)
        }
    }

    fn enqueue(&mut self, during: Option<Uuid>) {
        let id = if let Some(composer) = &self.queue.composer {
            let Ok(id) = composer.queue(self.input.clone(), during) else {
                self.notify(if during.is_some() {
                    legend!(self.keys,"Turn input limit reached · ", Queue => "F9"," queues a separate turn")
                } else {
                    "Queue unavailable · draft kept".into()
                });
                return;
            };
            id
        } else {
            // An isolated view, before a session has been connected.
            Uuid::new_v4()
        };
        let draft = self.take_draft();
        self.bind_review(id, &draft.0);
        self.queue.push(draft, id, during.is_some());
    }

    fn bind_review(&mut self, id: Uuid, text: &str) {
        if !text.starts_with('/')
            && let Some(source) = self.automatic.submission_source()
        {
            self.queue
                .prepared
                .insert(id, (self.session.clone(), Prepared::Review(source)));
        }
    }

    pub(super) fn return_draft(&mut self, command: String) {
        let cursor = command.len();
        self.prepend_draft((command, cursor, Default::default()));
    }

    pub(super) fn enqueue_prompt(&mut self, command: String, prepared: Option<(String, String)>) {
        // Idle Enter already removed this text from the editor. Keep it
        // local if another surface filled the queue before submission.
        let Some(input) = self.queue.composer.as_ref() else {
            return;
        };
        let cursor = command.len();
        match input.queue(command.clone(), None) {
            Ok(id) => {
                if let Some(content) = prepared {
                    self.queue
                        .prepared
                        .insert(id, (content.0, Prepared::Expanded(content.1)));
                } else if self.images_for_draft() {
                    let labels = std::mem::take(&mut self.images.labels);
                    let images = std::mem::take(&mut self.images.group);
                    self.queue
                        .prepared
                        .insert(id, (self.session.clone(), Prepared::Images(images, labels)));
                } else {
                    self.bind_review(id, &command);
                }
                self.queue
                    .push((command, cursor, Default::default()), id, false);
            }
            Err(_) => {
                self.return_draft(command);
                self.notify("Queue unavailable · draft kept");
            }
        }
    }

    /// Drain private receipts before applying the result of a turn.
    pub(super) fn drain_inputs(&mut self) -> bool {
        let Some(input) = self.queue.composer.clone() else {
            return false;
        };
        let mut dirty = false;
        let mut refused = VecDeque::new();
        let mut omitted_images = false;
        while let Some(receipt) = input.try_receipt() {
            let Some(index) = self.queue.ids.iter().position(|id| *id == receipt.id) else {
                continue;
            };
            if matches!(receipt.disposition, Disposition::Returned(None)) {
                // Group stopped drafts in composer order on settlement.
                continue;
            }
            omitted_images |= self.queue.has_images(index);
            let Some(draft) = self.queue.remove(index) else {
                continue;
            };
            dirty = true;
            match receipt.disposition {
                Disposition::Added => {
                    if let Some(turn) = self.active_operation_id.as_ref() {
                        self.transcript.push_addition(
                            &self.session,
                            turn,
                            self.queue.accepted,
                            draft.0,
                        );
                    }
                    self.queue.accepted += 1;
                    self.show_scene = false;
                }
                Disposition::Returned(Some(reason)) => {
                    refused.push_back(draft);
                    self.transcript
                        .push(("kuru".into(), format!("Message declined · {reason}")));
                    self.show_scene = false;
                }
                Disposition::Admitted | Disposition::Returned(None) => {}
            }
        }
        if !refused.is_empty() {
            self.restore_entries(
                refused,
                if omitted_images {
                    self.reattach_notice()
                } else {
                    "Declined text returned to draft".into()
                },
            );
        }
        dirty
    }

    fn take_draft(&mut self) -> SavedDraft {
        self.command_completion = None;
        self.edits = Default::default();
        (
            std::mem::take(&mut self.input),
            std::mem::take(&mut self.cursor),
            std::mem::take(&mut self.paste_chips),
        )
    }

    pub(super) fn queue_control(&mut self, key: KeyAction) {
        let Some((index, text)) = self.queue.selected() else {
            return;
        };
        match key {
            KeyAction::QueueNext => self.queue.selected = (index + 1) % self.queue.len(),
            KeyAction::QueuePrevious => {
                self.queue.selected = (index + self.queue.len() - 1) % self.queue.len()
            }
            KeyAction::QueueEdit if text.starts_with('/') && !self.input.is_empty() => {
                self.notify("Empty the draft before taking back a command");
            }
            KeyAction::QueueDiscard | KeyAction::QueueEdit if !self.queue.withdraw(index) => {
                self.notify("Message already being recorded");
            }
            KeyAction::QueueDiscard => {
                self.queue.remove(index);
                self.notify("Discarded queued input");
            }
            KeyAction::QueueEdit => {
                if self.queue.has_images(index) {
                    self.notify(self.reattach_notice());
                }
                if let Some(draft) = self.queue.remove(index) {
                    self.prepend_draft(draft);
                }
            }
            _ => {}
        }
    }

    fn prepend_draft(&mut self, (mut text, cursor, mut chips): SavedDraft) {
        if !self.input.is_empty() {
            text.push('\n');
            self.paste_chips.prepend(chips, text.len());
            text.push_str(&self.input);
        } else {
            std::mem::swap(&mut self.paste_chips, &mut chips);
        }
        self.input = text;
        self.edits = Default::default();
        self.cursor = cursor;
        self.mentions = None;
        self.command_completion = None;
    }

    /// Called before reading another terminal event. Successful turns and
    /// commands have already refreshed the session, model and review handles.
    pub(super) fn ready_for_input(&self) -> bool {
        !(self.busy
            || self.images.panel.is_some()
            || self.account.reviewing
            || self.picker.is_some_and(|picker| picker != Picker::Themes)
            || self.permission_prompt.is_some()
            || self.instruction_prompt.is_some()
            || self.permission_rows.is_some())
    }

    pub(super) fn next_queued_input(&mut self) -> Option<String> {
        if !self.ready_for_input() {
            return None;
        }
        if let Some(input) = &self.queue.composer {
            let text = &self.queue.entries.front()?.0;
            if !text.starts_with('/')
                || self.queue.prepared.contains_key(self.queue.ids.front()?)
                || self.command_registry.custom(text).is_some()
                || !input.take_command(*self.queue.ids.front()?)
            {
                return None;
            }
        }
        self.queue.remove(0).map(|(text, ..)| text)
    }

    pub(super) fn withdraw_queue(&mut self) {
        if self.queue.len() > 0 {
            if let Some(input) = &self.queue.composer {
                for &id in &self.queue.ids {
                    input.withdraw(id);
                }
            }
            let queue = std::mem::take(&mut self.queue);
            let notice = if queue.any_images() {
                self.reattach_notice()
            } else {
                "Queue stopped · unsent messages returned to draft".into()
            };
            self.restore_entries(queue.entries, notice);
        }
    }

    pub(super) fn take_workspace_draft(&mut self) -> WorkspaceDraft {
        self.drain_inputs();
        WorkspaceDraft {
            omitted_images: self.images.selected() || self.queue.any_images(),
            draft: self.take_draft(),
            unsent: std::mem::take(&mut self.queue).entries,
        }
    }

    pub(super) fn restore_workspace_draft(&mut self, saved: WorkspaceDraft) {
        (self.input, self.cursor, self.paste_chips) = saved.draft;
        self.restore_entries(
            saved.unsent,
            "Queue stopped · unsent messages returned to draft",
        );
        if saved.omitted_images {
            self.notify(self.reattach_notice());
        }
    }

    /// Build the prefix in one pass. Repeatedly inserting at the front of
    /// the live draft would copy the whole queue for each short message.
    fn restore_entries(&mut self, entries: VecDeque<SavedDraft>, notice: impl Into<String>) {
        let mut messages = String::new();
        let mut chips = composer::PasteChips::default();
        let mut commands = String::new();
        for (text, _, paste) in entries {
            if text.starts_with('/') {
                commands.push('\n');
                commands.push_str(&text);
            } else {
                if !messages.is_empty() {
                    messages.push('\n');
                }
                chips.append(paste, messages.len());
                messages.push_str(&text);
            }
        }
        if !commands.is_empty() {
            self.transcript.push((
                "kuru".into(),
                format!("Withdrawn commands (not run){commands}"),
            ));
            self.show_scene = false;
        }
        if !messages.is_empty() {
            let cursor = messages.len();
            self.prepend_draft((messages, cursor, chips));
            self.notify(notice);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn prepared_image_is_bound_to_one_ticket_and_the_original_message() {
        kuru_memory::test_support::closing(async {
            let id = Uuid::new_v4();
            let mut queue = Queue::default();
            queue.push(("prompt".into(), 6, Default::default()), id, false);
            let mut images = kuru_connectors::images::Attachments::default();
            images
                .push(
                    kuru_connectors::images::PreparedImage::from_bytes(
                        kuru_connectors::images::fixture_png(10, 8),
                    )
                    .await
                    .unwrap(),
                )
                .unwrap();
            queue
                .prepared
                .insert(id, ("session".into(), Prepared::Images(images, vec!["file".into()])));
            assert!(
                queue
                    .take_prepared(Uuid::new_v4(), "session", "prompt")
                    .unwrap()
                    .is_none()
            );
            for (session, text) in [("second", "prompt"), ("session", "correction")] {
                let mut stale = queue.clone();
                assert!(stale.take_prepared(id, session, text).is_err());
                assert!(stale.prepared.is_empty());
            }
            for action in ["take back", "queue stopped", "workspace changed"] {
                let mut view = super::super::tests::fixture();
                view.queue = queue.clone();
                match action {
                    "take back" => view.queue_control(KeyAction::QueueEdit),
                    "queue stopped" => view.withdraw_queue(),
                    _ => {
                        let carry = view.take_workspace_draft();
                        view.restore_workspace_draft(carry);
                    }
                }
                assert_eq!(view.input, "prompt");
                assert_eq!(
                    view.notice.as_deref(),
                    Some(view.reattach_notice().as_ref())
                );
                assert!(!view.queue.any_images());
            }
            let mut withdrawn = queue.clone();
            withdrawn.remove(0);
            assert!(withdrawn.prepared.is_empty());
            assert!(
                matches!(queue.take_prepared(id,"session","prompt"),Ok(Some(Prepared::Images(group, _))) if group.items()[0].dimensions()==(10,8))
            );
            assert!(
                queue
                    .take_prepared(id, "session", "prompt")
                    .unwrap()
                    .is_none()
            );
        })
        .await
    }

    #[test]
    fn prepared_mcp_input_stays_with_one_unmodified_local_submission() {
        let id = Uuid::new_v4();
        let draft = "/mcp prompt selected active";
        let mut queue = Queue::default();
        queue.push((draft.into(), draft.len(), Default::default()), id, false);
        queue
            .prepared
            .insert(id, ("origin".into(), Prepared::Expanded("filtered".into())));
        for (session, text) in [("other", draft), ("origin", "edited")] {
            let mut stale = queue.clone();
            assert!(stale.take_prepared(id, session, text).is_err());
            assert!(stale.take_prepared(id, "origin", draft).unwrap().is_none());
        }
        let mut withdrawn = queue.clone();
        withdrawn.remove(0);
        assert!(withdrawn.prepared.is_empty());
        assert!(
            queue
                .take_prepared(Uuid::new_v4(), "origin", draft)
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            queue.take_prepared(id, "origin", draft),
            Ok(Some(Prepared::Expanded(value))) if value == "filtered"
        ));
        assert!(queue.take_prepared(id, "origin", draft).unwrap().is_none());
    }
}
