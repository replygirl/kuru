use super::*;
use kuru_connectors::questions::Input;

impl Choices {
    pub(super) fn build(&self, view: &View, targets: &mut pointer::Targets) -> Option<Menu> {
        let mut m = Menu::default();
        if let Some(prompt) = &view.question {
            m.question(prompt);
            targets.question = Some(true);
        } else if let Some(panel) = &view.images.panel {
            m.images(view, panel);
        } else if let Some(prompt) = &view.instruction_prompt {
            m.tell("Project instruction review", &prompt.display);
            m.key("Trust once", TrustOnce);
            if prompt.persistent_allowed {
                m.key("Trust persistently", TrustPersist);
            }
            m.numbered(3, "Deny", Step::Press(TrustDeny));
            m.cancel = Some(TrustDeny);
            targets.decision = Some(KeyContext::Instruction);
        } else if let Some(prompt) = &view.permission_prompt {
            let display = &prompt.display;
            m.tell("Tool approval", &display.label);
            m.tell(
                if prompt.whole_tool {
                    "Exact grant scope (whole tool)"
                } else {
                    "Exact grant scope (literal project file)"
                },
                &display.scope,
            );
            m.tell("Preview", &display.preview);
            if !display.rememberable {
                m.tell(
                    "Once only",
                    display
                        .remember_disabled_reason
                        .as_deref()
                        .unwrap_or("Exact grant scope is unavailable."),
                );
            }
            m.key("Allow once", ApproveOnce);
            if display.rememberable {
                m.key("Allow for this session", ApproveSession);
                m.key("Always allow this scope", ApproveAlways);
            }
            m.numbered(4, "Deny", Step::Press(Deny));
            m.cancel = Some(Deny);
            targets.decision = Some(KeyContext::Approval);
        } else if let Some((target, share)) = view.account.review_details() {
            m.tell("Share this project's conversations and memory with", target);
            if share {
                m.key("Confirm sharing", AcceptAccount);
                m.key("Change selection to No", Withhold);
            } else {
                m.key("Select Yes for review", Share);
            }
            m.close("Decline", DeclineAccount);
            targets.account_review = true;
        } else if let Some(panel) = &view.notes {
            m.notes(panel);
            targets.confirmation = view.confirmation();
        } else if let Some(panel) = &view.review {
            m.review(panel);
            targets.confirmation = view.confirmation();
        } else if let Some(grants) = &view.permission_rows {
            let control = &view.automatic;
            if !control.message.is_empty() {
                m.tell("Permissions", &control.message);
            }
            if let Some(confirm) = control.confirm {
                m.tell(confirm.title(), &confirm.description());
                m.key("Confirm this change", GrantConfirm);
                m.close("Cancel", GrantClose);
                targets.confirmation = view.confirmation();
                return Some(m);
            }
            if let Some(edit) = &control.editor {
                m.tell("Private guidance", &control.detail());
                if !edit.value.is_empty() {
                    m.tell("Draft", &edit.value);
                }
                m.add("Edit guidance", Step::Edit(Field::Guidance));
                m.key("Clear draft", GrantClear);
                m.key("Save guidance", GrantApply);
                m.close("Cancel", GrantClose);
                return Some(m);
            }
            if control.session.is_some() {
                m.tell("Permissions", control.mode().unwrap_or_default());
                m.key("Next tab · Grants, Review, History", GrantTab);
                m.key("Previous tab", GrantBack);
                if control.tab != crate::ui::automatic::Tab::Grants {
                    let rows = control.rows();
                    if let Some(row) = rows.get(control.index) {
                        m.tell(control.tab.name(), row);
                    }
                    m.tell("Details", &control.detail());
                    if !rows.is_empty() {
                        m.arrows(control.index, rows.len(), GrantPrevious, GrantNext);
                    }
                    if control.tab == crate::ui::automatic::Tab::Review {
                        m.key("Change selected setting", GrantApply);
                    } else if !rows.is_empty() {
                        m.key("Clear review history", Revoke);
                    }
                    m.close(
                        if control.choosing {
                            "Back to review"
                        } else {
                            "Close"
                        },
                        GrantClose,
                    );
                    return Some(m);
                }
            }
            m.tell("Permission grants", &format!("{} entries", grants.len()));
            if let Some(row) = grants.get(view.permission_selected) {
                m.tell(
                    if row.persistent {
                        "Persistent grant"
                    } else {
                        "Session grant"
                    },
                    &row.label,
                );
                m.arrows(
                    view.permission_selected,
                    grants.len(),
                    GrantPrevious,
                    GrantNext,
                );
                m.key("Revoke this grant", Revoke);
            }
            m.close("Close", GrantClose);
        } else if let Some(picker) = view.picker {
            m.picker(view, picker, self.session);
        } else if let Some(recall) = &view.recall {
            m.tell("Prompt history", &view.recall_hint().unwrap_or_default());
            let (text, _) = view.paste_chips.project(&view.input, view.cursor);
            if recall.current().is_some() {
                m.tell("Preview", &text);
                m.key("Use in draft", RecallAccept);
            }
            m.key("Older prompt", RecallPrevious);
            m.key("Newer prompt", RecallNext);
            if recall.searching() {
                m.add("Edit search", Step::Edit(Field::History));
            } else {
                m.key("Search prompts", RecallReverse);
            }
            m.close("Return to saved draft", RecallClose);
        } else if let Some(search) = &view.transcript_search {
            m.tell("Public transcript search", &search.query);
            m.tell("", &search.status);
            if let Some((id, _)) = &search.last_match {
                m.message(view, id);
            }
            m.add("Edit query", Step::Edit(Field::Search));
            m.key("Next match", NextMatch);
            m.close("Close", CloseSearch);
        } else if view.transcript_navigation.selection.keyboard {
            m.tell("Copy public text", "");
            if let Some(id) = &view.transcript_navigation.selection.message {
                m.message(view, id);
                m.key("Copy selected message", CopySelected);
            }
            m.key("Previous message", SelectionPrevious);
            m.key("Next message", SelectionNext);
            m.close("Close", ClearSelection);
        } else if self.mentions
            && let Some(picker) = &view.mentions
        {
            m.tell("Project paths", &picker.status());
            let start = picker.selected / mentions::PAGE * mentions::PAGE;
            for i in start..picker.count().min(start + mentions::PAGE) {
                if let Some(path) = picker.path(i) {
                    m.add(path, Step::Mention(i));
                }
            }
            if start > 0 {
                m.key("Previous page", MentionPageUp);
            }
            if start + mentions::PAGE < picker.count() {
                m.key("Next page", MentionPageDown);
            }
            m.key(
                if picker.ignored {
                    "Hide ignored files"
                } else {
                    "Show ignored files"
                },
                ShowIgnored,
            );
            m.key("Keep literal text", MentionClose);
            m.back("Continue editing");
        } else if self.suggestions
            && let Some(list) = &view.command_completion
        {
            m.tell("Fill command", &list.hint);
            for (index, hit) in list.hits.iter().enumerate() {
                let label = match hit {
                    palette::Hit::Name(s) => format!("{} · {}", s.usage, s.summary),
                    palette::Hit::Value(value) => value.clone(),
                };
                m.add(&label, Step::FillSuggestion(index));
            }
            m.back("Back to draft");
        } else if self.controls {
            m.controls(view);
        } else {
            return None;
        }
        Some(m)
    }
}

impl Menu {
    fn message(&mut self, view: &View, id: &transcript::ItemId) {
        if let Some((label, text)) = view
            .transcript
            .items
            .iter()
            .zip(view.transcript.iter())
            .find_map(|(item, entry)| (&item.id == id).then_some(entry))
        {
            self.tell(label, text);
        }
    }

    fn arrows(&mut self, index: usize, count: usize, previous: KeyAction, next: KeyAction) {
        if index > 0 {
            self.key("Previous", previous);
        }
        if index + 1 < count {
            self.key("Next", next);
        }
    }

    fn controls(&mut self, view: &View) {
        self.tell(
            "Controls",
            "Enter a number and press Enter. Type /help at the prompt for commands.",
        );
        if !view.busy {
            self.key("Model", Model);
            self.key("Effort", Effort);
            self.key("Framework", Mode);
            self.key("Permissions", Permissions);
            self.key("Parts", Parts);
            self.key("Notes", Notes);
            self.key("Attach images", Images);
            self.key("Prompt history", History);
            self.key("External editor", Editor);
        } else {
            self.key("Cancel current work", Cancel);
            self.key("Stop a read", CancelRead);
        }
        self.key("Theme", Theme);
        self.key("Search conversation", Find);
        self.key("Copy a public message", CopyMode);
        if !view.tool_cards.is_empty() {
            self.cards(view);
        }
        if let Some(order) = view.queue.shared_order() {
            self.tell("Shared queue", &order);
        }
        if view.queue.len() > 0 {
            if let Some((index, text)) = view.queue.selected() {
                self.tell(
                    &format!("Queued input {}", index + 1),
                    &text.chars().take(80).collect::<String>(),
                );
            }
            self.key("Previous queued input", QueuePrevious);
            self.key("Next queued input", QueueNext);
            self.key("Return selected input to draft", QueueEdit);
            self.key("Discard selected input", QueueDiscard);
        }
        if view.active_program().is_some() {
            self.key("Exit program", ExitProgram);
        }
        self.back("Return to prompt");
    }

    fn cards(&mut self, view: &View) {
        use kuru_connectors::CheckpointDiff;
        self.key("Review next tool", NextTool);
        if view.tool_cards.len() > 1 {
            self.key("Review previous tool", PreviousTool);
        }
        let Some(entry) = view
            .tool_cards
            .iter()
            .find(|entry| Some(&entry.card.id) == view.selected_tool_card.as_ref())
        else {
            return;
        };
        let card = &entry.card;
        self.tell(&format!("Tool {}", card.ordinal), &card.name);
        if card.private_content {
            self.tell("Private call", "Arguments and result withheld");
            return;
        }
        if let Some(target) = &card.target {
            self.tell("Target", target);
        }
        if card.checkpoint_id.is_none() {
            return;
        }
        if !entry.expanded {
            self.key("Inspect checked file change", ToggleTool);
            return;
        }
        match entry.diff.as_deref() {
            Some(CheckpointDiff::Available { text, .. }) if !entry.loading => {
                self.tell("Checked file change", text);
                if let Some(page) = entry.paged_diff() {
                    self.key(
                        if page.next.is_some() {
                            "Next change page"
                        } else {
                            "Return to overview"
                        },
                        RevealTool,
                    );
                }
            }
            Some(CheckpointDiff::Unavailable { reason }) => {
                self.tell("Checked file change", reason)
            }
            _ => self.tell("Reading recorded change", ""),
        }
        self.key("Close change", ToggleTool);
    }

    fn picker(&mut self, view: &View, picker: Picker, detail: bool) {
        let options = view.options();
        if picker == Picker::Sessions
            && detail
            && let Some(label) = options.get(view.selected)
        {
            self.tell("Session", label);
            if let Some(session) = view
                .sessions
                .iter()
                .find(|session| session_picker_label(session) == *label)
            {
                if session.catalog.lifecycle_state == SessionLifecycleState::Removed {
                    self.key("Restore", Restore);
                } else {
                    self.key("Resume", PickerAccept);
                    if session.catalog.head_node_id.is_some() {
                        self.key("Fork", Fork);
                    }
                    if session.id != view.session {
                        self.key("Remove", Remove);
                    }
                }
                self.key("Rename", Rename);
            }
            self.back("Back to sessions");
            return;
        }
        let title = match picker {
            Picker::Themes => "Theme",
            Picker::Models => "Model",
            Picker::Efforts => "Effort",
            Picker::Modes => "Framework",
            Picker::Sessions => "Sessions",
            Picker::SessionBoundaries => "Fork at a settled boundary",
            Picker::NoteOwners => "Notes owner",
        };
        self.tell(title, &view.query);
        if let Some(part) = &view.model_target {
            self.tell("For part", &part.id);
        }
        for (index, label) in options.iter().enumerate() {
            if picker == Picker::Modes {
                self.add(
                    &format!("{label} ({})", scene::identity(view, label).title),
                    Step::Pick(index),
                );
            } else {
                self.add(label, Step::Pick(index));
            }
        }
        if picker == Picker::SessionBoundaries && view.session_boundaries_next.is_some() {
            self.key("Older boundaries", PickerOlder);
        }
        self.add("Filter options", Step::Edit(Field::Filter));
        self.close("Cancel", PickerCancel);
    }

    fn review(&mut self, panel: &inspection::Panel) {
        self.tell(panel.title, &panel.context);
        self.tell("", &panel.notice);
        if let Some(row) = panel.rows.get(panel.selected) {
            self.tell(
                &format!("Item {} of {}", panel.selected + 1, panel.rows.len()),
                &row.label,
            );
            self.tell("Details", &row.detail);
        }
        let guide = panel.guide();
        self.tell("", guide.question.trim_end());
        if panel.confirmation() != Some(ReviewConfirm) {
            self.arrows(panel.selected, panel.rows.len(), ReviewPrevious, ReviewNext);
        }
        for (action, _, label) in guide.actions {
            match action {
                // Details are already printed into native scrollback.
                ReviewPageUp | ReviewPrevious => {}
                ReviewClose => self.close(label, action),
                _ => self.key(label, action),
            }
        }
    }

    fn notes(&mut self, panel: &notes::Panel) {
        self.tell("Private notes", &panel.data.identity);
        if panel.data.truncated {
            self.tell("Earlier notes omitted", "");
        }
        self.tell("", &panel.status);
        if !panel.data.notes.is_empty() {
            self.tell(
                &format!("Note {} of {}", panel.index + 1, panel.data.notes.len()),
                &panel.reading(),
            );
            match &panel.action {
                notes::Action::Read => {
                    self.arrows(panel.index, panel.data.notes.len(), NotePrevious, NoteNext);
                    self.key("Edit this note", NoteEdit);
                    self.key("Review forgetting this note", NoteForget);
                }
                notes::Action::Edit { text, .. } => {
                    self.tell("Replacement", text);
                    self.add("Continue editing", Step::Edit(Field::Note));
                    self.key("Confirm replacement", NoteConfirm);
                }
                notes::Action::Forget => self.key("Confirm forgetting this note", NoteConfirm),
            }
        }
        self.close(
            if matches!(panel.action, notes::Action::Read) {
                "Close"
            } else {
                "Cancel"
            },
            NoteClose,
        );
    }

    fn images(&mut self, view: &View, panel: &attachments::Panel) {
        self.tell("Attach images", &panel.path);
        self.tell("", panel.hint.as_deref().unwrap_or(""));
        let images = &view.images.labels;
        if let Some(label) = images.get(panel.selected) {
            self.tell("Selected", label);
            self.arrows(panel.selected, images.len(), ImagePrevious, ImageNext);
            self.key("Remove image", ImageRemove);
        }
        self.add("Edit project path", Step::Edit(Field::Image));
        if !panel.path.is_empty() {
            self.key("Attach this file", AttachFile);
        }
        self.key("Attach clipboard image", Clipboard);
        self.close("Close", ImageClose);
    }

    fn question(&mut self, prompt: &question::Prompt) {
        let q = &prompt.question;
        let public = matches!(q.input, Input::PublicAnswer);
        self.tell(
            if public {
                "Public question"
            } else {
                "Private question"
            },
            &q.requester,
        );
        self.tell("Question", &q.message);
        if public {
            self.tell(
                "Notice",
                "The question and answer will be saved in the public transcript.",
            );
        }
        self.tell("", prompt.notice.as_deref().unwrap_or(""));
        if let Input::Link { host, url } = &q.input {
            self.tell("Open in browser", host);
            self.tell("Check the full address", url);
            self.key("Open address", Answer);
        } else {
            self.tell("Response", "No passwords or keys.");
            for (index, edit) in prompt.edits.iter().enumerate() {
                let label = match &q.input {
                    Input::Form(fields) => format!(
                        "Field {}{}",
                        fields[index].label,
                        if fields[index].required {
                            " (required)"
                        } else {
                            ""
                        }
                    ),
                    _ => "Your answer".into(),
                };
                let value = kuru_connectors::project_text(edit).unwrap_or_default();
                self.tell(&label, &value);
                self.add(&format!("Edit {label}"), Step::Edit(Field::Question(index)));
            }
            self.key("Send response", Answer);
        }
        self.key("Decline", Decline);
        self.close("Dismiss", Dismiss);
    }
}
