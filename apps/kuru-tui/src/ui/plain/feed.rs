//! Incremental reading order over the existing bounded display projections.
//! The cursors retain item identities, never copies of the public transcript.
use super::*;
use kuru_runtime::{ToolCardState, ToolOutcome};
use transcript::{ItemId, Origin};

#[derive(Default)]
pub(super) struct Feed {
    session: Option<String>,
    active: Option<String>,
    epoch: Option<u64>,
    // Keep the live page across clear and historical page swaps. Locals
    // can acquire a durable ID before the next page is installed.
    shown: BTreeSet<ItemId>,
    bound: BTreeSet<ItemId>,
    local: BTreeSet<uuid::Uuid>,
    cards: BTreeMap<String, ToolCardState>,
    card_epoch: Option<u64>,
    omitted: u64,
    omitted_transcript: (u64, u64),
    status: String,
    voice: Option<String>,
    account: Option<String>,
    personal: String,
}

impl Feed {
    pub(super) fn append(
        &mut self,
        view: &mut View,
        notice: Option<&str>,
        targets: &mut pointer::Targets,
        lines: &mut String,
    ) {
        if self.session.as_ref() != Some(&view.session) {
            *self = Self {
                session: Some(view.session.clone()),
                ..Self::default()
            };
            line(lines, "Local user", &view.local_user);
            line(lines, "Session", &view.session);
            line(lines, "Framework", &view.mode);
            line(lines, "Model", &view.model);
            line(lines, "Effort", &view.effort);
            line(
                lines,
                "Commands",
                &format!(
                    "{} lists numbered completions. Fill a command before sending it.",
                    view.keys.hint(KeyAction::Fill, "Tab")
                ),
            );
            line(
                lines,
                "Prompt",
                &format!(
                    "{} sends. Submit an empty line for numbered controls. Ctrl+C cancels or quits.",
                    view.keys.hint(KeyAction::Send, "Enter")
                ),
            );
        }
        if let Some(message) = notice {
            line(lines, "Notice", message);
        }
        if let Some(offer) = view.automatic.offer(usize::MAX) {
            line(lines, "Permissions", &offer);
            targets.model_offer = true;
            view.automatic.invite = false;
        }
        self.access(view, targets, lines);
        let starting =
            self.active != view.active_operation_id && view.active_operation_id.is_some();
        if starting {
            self.transcript(view, lines);
            line(lines, "Work started", &view.mode);
        }
        self.active.clone_from(&view.active_operation_id);
        let voice = view.voice.visible().then(|| view.voice.label(&view.keys));
        if self.voice != voice {
            line(lines, "Voice", voice.as_deref().unwrap_or("Off"));
            self.voice = voice;
        }
        let status_changed = self.status != view.status;
        let mut activity_status = false;
        for activity in view.activity.drain(..) {
            activity_status |= activity.starts_with(&view.status);
            line(lines, "Activity", &activity);
        }
        self.tools(view, lines);
        self.transcript(view, lines);
        if status_changed {
            self.status.clone_from(&view.status);
            if !activity_status
                && !starting
                && !view.status.is_empty()
                && !view.status.starts_with("Complete")
            {
                line(lines, "Status", &view.status);
            }
        }
        if let Some(notice) = view.notice.take() {
            line(lines, "Notice", &notice);
        }
    }

    fn access(&mut self, view: &View, targets: &mut pointer::Targets, lines: &mut String) {
        if let Some(report) = &view.personal {
            let mut text = crate::personal::status(report).to_owned();
            if let Some(target) = &report.recipient {
                text.push_str(" · Recipient ");
                text.push_str(target);
                targets.personal_recipient = true;
            }
            if self.personal != text {
                line(lines, "Memory", &format!("{text} · /personal to review"));
                self.personal = text;
            }
        } else {
            self.personal.clear();
        }
        if !view.account.reviewing {
            let next = view.account.text(&view.keys);
            if self.account != next {
                if let Some(text) = &next {
                    line(lines, "Account", text);
                }
                self.account = next;
            }
        }
    }

    fn transcript(&mut self, view: &View, lines: &mut String) {
        let transcript = &view.transcript;
        if self.epoch == Some(transcript.epoch) {
            return;
        }
        let first = self.epoch.is_none();
        self.epoch = Some(transcript.epoch);
        let live = view.transcript_search.is_none()
            && !view.transcript_navigation.selection.keyboard
            && transcript.pages.len() == 1
            && transcript.newer_target().is_none();
        let omitted = (transcript.omitted_records(), transcript.local_omitted);
        if omitted != self.omitted_transcript {
            if first && live && omitted.0 > 0 {
                line(
                    lines,
                    "Earlier records outside this window",
                    &omitted.0.to_string(),
                );
            }
            if omitted.1 > self.omitted_transcript.1 {
                line(lines, "Local items omitted", &omitted.1.to_string());
            }
            self.omitted_transcript = omitted;
        }
        let mut next = BTreeSet::new();
        let mut bound = BTreeSet::new();
        let mut local = BTreeSet::new();
        for (item, (role, body)) in transcript.items.iter().zip(transcript.iter()) {
            if item.local {
                if !matches!(item.id, ItemId::Local(_)) {
                    bound.insert(item.id.clone());
                }
                local.insert(item.projection);
                if self.local.contains(&item.projection) {
                    continue;
                }
            } else if live {
                next.insert(item.id.clone());
                if self.shown.contains(&item.id) || self.bound.contains(&item.id) {
                    continue;
                }
            } else {
                // Search and copy menus already label the selected message.
                continue;
            }
            let label = match item.origin {
                Origin::Person => "You",
                Origin::Added => "Added input",
                Origin::Question => "Public question",
                Origin::Answer => "Your answer",
                Origin::Shell => "Shell",
                Origin::Reply => &format!("Speaker {role}"),
                Origin::Channel | Origin::Notice => role,
            };
            line(lines, label, body);
            if let Some(metadata) = view.completion_metadata.get(&item.id) {
                line(lines, "Complete", metadata);
            }
        }
        if live {
            self.shown = next;
        }
        self.bound = bound;
        self.local = local;
    }

    fn tools(&mut self, view: &View, lines: &mut String) {
        if self.card_epoch == Some(view.tool_card_epoch) {
            return;
        }
        self.card_epoch = Some(view.tool_card_epoch);
        let mut current = BTreeMap::new();
        for entry in &view.tool_cards {
            let card = &entry.card;
            current.insert(card.id.clone(), card.state);
            let prior = self.cards.get(&card.id);
            if prior == Some(&card.state) {
                continue;
            }
            if prior.is_none() {
                let actor = view.actor_name(&card.actor_id);
                let name = card
                    .mcp
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| card.name.clone());
                line(lines, &format!("Tool {} by {actor}", card.ordinal), &name);
                if card.source_view != "main" {
                    line(lines, "Candidate", &card.source_view);
                }
                if card.private_content {
                    line(lines, "Private call", "Arguments and result withheld");
                } else if let Some(arguments) = &card.arguments {
                    line(lines, "Arguments", arguments);
                }
            }
            let outcome = match card.state {
                ToolCardState::Pending => continue,
                ToolCardState::Settled(ToolOutcome::Unknown) => {
                    "Outcome unknown. Check effects before retrying".into()
                }
                ToolCardState::Settled(outcome) => format!("{outcome:?}"),
                ToolCardState::Interrupted => "Interrupted. Exact outcome unavailable".into(),
            };
            line(lines, &format!("Tool {} outcome", card.ordinal), &outcome);
            if !card.private_content
                && let Some(output) = &card.output
            {
                let text = render::linear_result(&card.name, output);
                line(lines, "Result", text.trim_end_matches('\n'));
            }
        }
        self.cards = current;
        if self.omitted < view.tool_cards_omitted {
            line(
                lines,
                "Older tool cards omitted",
                &view.tool_cards_omitted.to_string(),
            );
        }
        self.omitted = view.tool_cards_omitted;
    }
}
