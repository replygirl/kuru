//! Controls for the originating terminal. Settings stay outside the harness
//! mutex so the user can interrupt a pending classification.
use super::*;
use crate::permission_store::review::Preferences;
use kuru_connectors::permissions::review::{
    MAX_GUIDANCE, Observation, PermissionMode, ReviewSession, ReviewSettings, ReviewSource,
    Unavailable,
};
use kuru_runtime::control::Admitted;

mod model;
use kuru_connectors::permissions::{local::LocalReviewer, review::Reviewer};
pub(super) use model::{Controller, Update};
use model::{MIB, State};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    #[default]
    Grants,
    Review,
    History,
}

impl Tab {
    pub(super) const ALL: [Self; 3] = [Self::Grants, Self::Review, Self::History];
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Grants => "Grants",
            Self::Review => "Review",
            Self::History => "History",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Confirm {
    HostShell,
    Jev,
    Install,
    Remove,
}

impl Confirm {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::HostShell => "Host shell",
            Self::Jev => "Use Jev",
            Self::Install => "Use Local",
            Self::Remove => "Remove model",
        }
    }

    pub(super) fn description(self) -> String {
        match self {
            Self::HostShell => {
                "Review ordinary unrestricted commands this session? They can use the network and change files as you. Kuru will still ask before overriding a restricted shell."
            }
            Self::Install => return format!("Select Local here and download {MIB} MiB from Hugging Face? Shared model for simple docs and checks. Until ready, Kuru asks you. Your chat still uses its provider."),
            Self::Remove => "Remove the shared model from this device? All checkouts using it will ask you for permission until you reinstall. No reviewer will switch to the cloud.",
            Self::Jev => {
                "Send your request, private guidance and tool arguments, including proposed file contents, to TypeSafe for automatic review? Requires TYPESAFE_API_KEY. Saved for this checkout."
            }
        }.into()
    }
}

#[derive(Clone, Default)]
pub(super) struct Panel {
    pub(super) session: Option<Arc<ReviewSession>>,
    pub(super) tab: Tab,
    pub(super) index: usize,
    pub(super) editor: Option<Editor>,
    pub(super) confirm: Option<Confirm>,
    pub(super) message: String,
    pub(super) unavailable: bool,
    pub(super) invite: bool,
    pub(super) choosing: bool,
    model: State,
}

impl std::fmt::Debug for Panel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PermissionPanel")
            .field("tab", &self.tab)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub(super) struct Editor {
    pub(super) value: String,
    pub(super) cursor: usize,
}

pub(super) fn attach(
    turn: Admitted,
    harness: &Harness,
    session: Arc<ReviewSession>,
    source: ReviewSource,
    local: Option<Arc<LocalReviewer>>,
) -> Admitted {
    // A recipient change revokes pending review. Only the next local user
    // submission can give the new recipient access to that submission.
    let reviewer = match source {
        ReviewSource::Provider => harness.permission_reviewer(),
        ReviewSource::Jev => kuru_connectors::review_transport::jev(),
        ReviewSource::Local => local
            .map(|r| r as Arc<dyn Reviewer>)
            .context("local reviewer unavailable"),
    }
    .unwrap_or_else(|_| Arc::new(Unavailable(source)));
    turn.with_permission_review(session, reviewer)
}

pub(super) fn start(
    view: &mut View,
    switches: Option<&WorkspaceSwitch>,
    harness: &Harness,
) -> Option<Controller> {
    let launcher = &switches?.launcher;
    if harness.permission_service().is_guest() {
        return None;
    }
    let result = launcher
        .permission_preferences(harness.workspace_project().workspace_root())
        .and_then(|store| {
            view.automatic.session = Some(ReviewSession::new(store.settings())?);
            Ok(store)
        });
    match result {
        Ok(store) => Some(Controller::new(store, &mut view.automatic)),
        Err(_) => {
            view.automatic.unavailable = true;
            view.notify("Explicit prompts · cannot read private permission preferences");
            None
        }
    }
}

fn label(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Auto => "Auto",
        PermissionMode::Explicit => "Explicit",
    }
}

fn source(name: ReviewSource) -> &'static str {
    match name {
        ReviewSource::Provider => "Current provider",
        ReviewSource::Local => "Local",
        ReviewSource::Jev => "Jev · TypeSafe",
    }
}

fn history_row(row: &Observation) -> String {
    let effect = match row.reason.action() {
        kuru_core::PermissionAction::Allow => "Allowed",
        kuru_core::PermissionAction::Deny => "Denied",
        kuru_core::PermissionAction::Ask => "Asked",
    };
    let tool = match row.tool {
        NativeTool::FileWrite => "write or edit",
        NativeTool::FileDelete => "delete",
        NativeTool::Shell => "shell",
        NativeTool::ShellStart => "background shell",
        NativeTool::WebFetch => "web fetch",
        NativeTool::WebSearch => "web search",
        NativeTool::Delegate => "delegate",
        _ => "tool",
    };
    format!("{effect} · {tool} · {}", row.reason.label())
}

impl Panel {
    pub(super) fn submission_source(&self) -> Option<ReviewSource> {
        let settings = self.session.as_ref()?.settings();
        (settings.mode == PermissionMode::Auto).then_some(settings.source)
    }

    pub(super) fn switch_session(&mut self) {
        self.select(Tab::Grants);
        let Some(previous) = self.session.take() else {
            return;
        };
        let mut settings = previous.settings();
        settings.unrestricted_shell = false;
        // Retire outstanding handles before exposing a fresh, empty history.
        // A failed handoff leaves this terminal on ordinary human prompts.
        self.session = previous
            .configure(ReviewSettings {
                mode: PermissionMode::Explicit,
                ..Default::default()
            })
            .and_then(|()| ReviewSession::new(settings))
            .ok();
        self.unavailable = self.session.is_none();
    }

    pub(super) fn mode(&self) -> Option<&'static str> {
        self.session
            .as_ref()
            .map(|s| label(s.mode()))
            .or(self.unavailable.then_some("Explicit"))
    }

    pub(super) fn select(&mut self, tab: Tab) {
        self.tab = tab;
        self.index = 0;
        self.message.clear();
        self.editor = None;
        self.confirm = None;
        self.choosing = false;
    }

    pub(super) fn rows(&self) -> Vec<String> {
        let Some(session) = &self.session else {
            return vec![];
        };
        if self.choosing {
            return self.reviewer_rows(session.settings().source);
        }
        match self.tab {
            Tab::Grants => vec![],
            Tab::Review => {
                let settings = session.settings();
                vec![
                    format!("Mode · {}", label(settings.mode)),
                    format!("Reviewer · {}", source(settings.source)),
                    format!(
                        "Guidance · {}",
                        if settings.guidance.is_empty() {
                            "None"
                        } else {
                            "Set privately"
                        }
                    ),
                    format!(
                        "Host shell · {}",
                        if settings.unrestricted_shell {
                            "Review this session"
                        } else {
                            "Ask me"
                        }
                    ),
                ]
            }
            Tab::History => session.recent().iter().rev().map(history_row).collect(),
        }
    }

    pub(super) fn detail(&self) -> String {
        let Some(session) = &self.session else {
            return String::new();
        };
        let settings = session.settings();
        if let Some(confirm) = self.confirm {
            return confirm.description();
        }
        if self.choosing {
            return self.reviewer_detail();
        }
        if let Some(e) = &self.editor {
            return format!(
                "Private guidance · {} / {MAX_GUIDANCE} bytes\nShared only with your chosen reviewer. Leave blank to clear.",
                e.value.len()
            );
        }
        match self.tab {
            Tab::Review => match self.index {
                0 => "Auto reviews unresolved actions. Explicit prompts you. Your rules and saved grants apply in both modes.",
                1 if settings.source == ReviewSource::Local && self.model != State::Installed => "Local unavailable · Kuru will ask you. Open to manage the model or change reviewer.",
                1 => "Choose the current provider, Jev or a local model. You can manage the optional download here.",
                2 => "Add private reviewer instructions for this checkout. Guidance cannot change existing rules or grant permission.",
                _ => "Host commands have your user privileges. Review needs separate consent each session. Restricted shell exceptions always ask.",
            }
            .into(),
            Tab::History => {
                let Some(row) = session.recent().into_iter().rev().nth(self.index) else {
                    return "No automatic reviews yet. Existing grants and rules skip classification.".into();
                };
                let tokens = match (row.input_tokens, row.output_tokens) {
                    (Some(i), Some(o)) => format!("{i} in · {o} out"),
                    _ if row.passes == 0 => "No model call".into(),
                    _ => "Usage unknown".into(),
                };
                let passes = if row.passes == 1 { "pass" } else { "passes" };
                format!(
                    "{} · {} ms · {} {passes} · {tokens}",
                    source(row.source), row.elapsed.as_millis(), row.passes
                )
            }
            Tab::Grants => String::new(),
        }
    }

    pub(super) fn paste(&mut self, text: &str) {
        let Some(edit) = &mut self.editor else { return };
        if edit.value.len().saturating_add(text.len()) > MAX_GUIDANCE
            || !ReviewSettings::valid_guidance(text)
        {
            self.message = format!("Use one plain line up to {MAX_GUIDANCE} bytes without secrets");
            return;
        }
        edit.value.insert_str(edit.cursor, text);
        edit.cursor = composer::grapheme_at_or_after(&edit.value, edit.cursor + text.len());
        self.message.clear();
    }

    fn begin_edit(&mut self, settings: ReviewSettings) {
        self.index = 2;
        self.editor = Some(Editor {
            cursor: settings.guidance.len(),
            value: settings.guidance,
        });
    }
}

impl View {
    fn permission_notice(&mut self, message: impl Into<String>) {
        let message = message.into();
        if self.permission_rows.is_some() {
            self.automatic.message.clone_from(&message);
        }
        self.notify(message);
    }

    pub(super) fn permission_command(
        &mut self,
        args: &str,
        service: &PermissionService,
        controller: Option<&mut Controller>,
    ) -> Result<()> {
        // The transfer can outlive the session that started it when a
        // competing terminal changes the saved checkout preferences.
        if args == "local cancel" {
            self.permission_notice(if controller.as_deref().is_some_and(Controller::cancel) {
                "Canceling download…"
            } else {
                "No local download in progress"
            });
            return Ok(());
        }
        let Some(session) = self.automatic.session.clone() else {
            if args.is_empty() {
                open_permission_inspector(service, self)?;
            } else {
                self.notify("Review unavailable · using explicit prompts");
            }
            return Ok(());
        };
        let Some(controller) = controller else {
            return Ok(());
        };
        let mut settings = session.settings();
        let mut install = false;
        if args != "confirm" {
            controller.refresh(&mut self.automatic);
        }
        let message = match args {
            "reviewer" | "local" | "local reinstall" | "local remove" | "reviewer local"
                if args != "reviewer local" || self.automatic.model != State::Installed =>
            {
                if self.permission_rows.is_none() {
                    open_permission_inspector(service, self)?;
                }
                self.automatic.choose(if args == "reviewer" {
                    settings.source
                } else {
                    ReviewSource::Local
                });
                self.automatic.confirm = match (args, self.automatic.model) {
                    ("local remove", State::Installed) => Some(Confirm::Remove),
                    ("local reinstall", State::Installed | State::Missing)
                    | ("reviewer local" | "local", State::Missing) => Some(Confirm::Install),
                    _ => None,
                };
                return Ok(());
            }
            "confirm" if self.automatic.confirm == Some(Confirm::Remove) => {
                self.automatic.confirm = None;
                // Discard any outstanding verdict from the old asset.
                if settings.source == ReviewSource::Local {
                    session.configure(settings)?;
                }
                controller.remove(&mut self.automatic);
                return Ok(());
            }
            "reviewer local" | "confirm"
                if args == "reviewer local" || self.automatic.confirm == Some(Confirm::Install) =>
            {
                install = args == "confirm";
                self.automatic.confirm = None;
                settings.source = ReviewSource::Local;
                if install {
                    "Local selected · downloading · /permissions local cancel".into()
                } else if self.busy {
                    "Local · applies to your next request".into()
                } else {
                    "Reviewer · Local".into()
                }
            }
            "" | "review" | "history" | "guidance" | "shell review" | "reviewer jev" => {
                if self.permission_rows.is_none() {
                    open_permission_inspector(service, self)?;
                }
                let choosing = self.automatic.choosing;
                self.automatic.select(match args {
                    "" => Tab::Grants,
                    "history" => Tab::History,
                    _ => Tab::Review,
                });
                if args == "guidance" {
                    self.automatic.begin_edit(settings);
                }
                if args == "shell review" {
                    self.automatic.index = 3;
                    self.automatic.confirm = Some(Confirm::HostShell);
                }
                if args == "reviewer jev" {
                    self.automatic.choosing = choosing;
                    self.automatic.index = 1;
                    self.automatic.confirm = Some(Confirm::Jev);
                }
                return Ok(());
            }
            "explicit" | "auto" => {
                settings.mode = if args == "auto" {
                    PermissionMode::Auto
                } else {
                    PermissionMode::Explicit
                };
                format!(
                    "{} permissions · {}",
                    label(settings.mode),
                    source(settings.source)
                )
            }
            "reviewer provider" | "confirm"
                if args == "reviewer provider" || self.automatic.confirm == Some(Confirm::Jev) =>
            {
                self.automatic.confirm = None;
                settings.source = if args == "reviewer provider" {
                    ReviewSource::Provider
                } else {
                    ReviewSource::Jev
                };
                if self.busy {
                    format!("{} · applies to your next request", source(settings.source))
                } else if settings.source == ReviewSource::Jev
                    && !kuru_connectors::review_transport::jev_configured()
                {
                    "Jev selected · set TYPESAFE_API_KEY to enable reviews".into()
                } else {
                    format!("Reviewer · {}", source(settings.source))
                }
            }
            "save" if self.automatic.editor.is_some() => {
                let Some(editor) = &self.automatic.editor else {
                    return Ok(());
                };
                settings.guidance = editor.value.trim().into();
                if settings.validate().is_err() {
                    self.permission_notice(
                        "Use plain guidance without secrets or control characters",
                    );
                    return Ok(());
                }
                self.automatic.editor = None;
                if settings.guidance.is_empty() {
                    "Guidance cleared".into()
                } else {
                    "Guidance saved privately".into()
                }
            }
            "shell ask" | "confirm"
                if args == "shell ask" || self.automatic.confirm == Some(Confirm::HostShell) =>
            {
                self.automatic.confirm = None;
                settings.unrestricted_shell = args == "confirm";
                if settings.unrestricted_shell {
                    "Host shell review on for this session".into()
                } else {
                    "Host shell review off".into()
                }
            }
            _ => {
                self.permission_notice("Use /permissions, auto, explicit, review, guidance, history, local or reviewer provider|jev|local");
                return Ok(());
            }
        };

        // Invalidate pending verdicts before touching disk. A concurrent
        // writer or an uncertain save must never turn on automatic approval.
        let store = &mut controller.preferences;
        let mut saved = settings.clone();
        saved.unrestricted_shell = false;
        if saved != store.settings() {
            session.configure(ReviewSettings {
                mode: PermissionMode::Explicit,
                ..session.settings()
            })?;
            if store.save(&saved).is_err() {
                // A later request for Auto could match our stale in-memory
                // copy and skip the comparison against the other writer.
                self.automatic.session = None;
                self.automatic.unavailable = true;
                self.automatic.select(Tab::Grants);
                self.permission_notice(
                    "Could not save preferences · using Explicit here · reopen to reload",
                );
                return Ok(());
            }
        }
        session.configure(settings)?;
        if install {
            controller.install(&mut self.automatic);
        } else if self.automatic.choosing {
            self.automatic.select(Tab::Review);
            self.automatic.index = 1;
        }
        self.permission_notice(message);
        Ok(())
    }

    pub(super) fn permission_key(&mut self, key: KeyEvent) -> Option<String> {
        let action = self.keys.lookup(KeyContext::Grants, key);
        let panel = &mut self.automatic;
        let press = key.kind == KeyEventKind::Press;
        panel.message.clear();
        if action == KeyAction::GrantClose {
            if panel.editor.take().is_none() && panel.confirm.take().is_none() {
                if panel.choosing {
                    panel.select(Tab::Review);
                    panel.index = 1;
                } else {
                    self.permission_rows = None;
                    panel.select(Tab::Grants);
                }
            }
            return None;
        }
        if panel.confirm.is_some() {
            return (press && action == KeyAction::GrantConfirm)
                .then(|| "/permissions confirm".into());
        }
        if let Some(edit) = &mut panel.editor {
            if press && action == KeyAction::GrantApply {
                return Some("/permissions save".into());
            }
            let start = composer::previous_grapheme(&edit.value, edit.cursor);
            let end = composer::next_grapheme(&edit.value, edit.cursor);
            match self.keys.lookup(KeyContext::Edit, key) {
                KeyAction::Erase => {
                    edit.value.replace_range(start..edit.cursor, "");
                    edit.cursor = start;
                }
                KeyAction::DeleteNext => edit.value.replace_range(edit.cursor..end, ""),
                KeyAction::MoveLeft => edit.cursor = start,
                KeyAction::MoveRight => edit.cursor = end,
                KeyAction::LineStart | KeyAction::Start => edit.cursor = 0,
                KeyAction::LineEnd | KeyAction::EndDraft => edit.cursor = edit.value.len(),
                _ if action == KeyAction::GrantClear => {
                    edit.value.clear();
                    edit.cursor = 0;
                }
                _ if !key
                    .modifiers
                    .intersects(KeyModifiers::ALT | KeyModifiers::CONTROL) =>
                {
                    if let KeyCode::Char(c) = key.code
                        && !c.is_control()
                    {
                        panel.paste(c.encode_utf8(&mut [0; 4]));
                    }
                }
                _ => {}
            }
            return None;
        }
        if panel.session.is_some() && matches!(action, KeyAction::GrantTab | KeyAction::GrantBack) {
            let current = panel.tab as usize;
            let offset = if action == KeyAction::GrantTab {
                1
            } else {
                Tab::ALL.len() - 1
            };
            panel.select(Tab::ALL[(current + offset) % Tab::ALL.len()]);
            return None;
        }
        if panel.tab == Tab::Grants {
            let rows = self.permission_rows.as_ref()?;
            match action {
                KeyAction::GrantPrevious => {
                    self.permission_selected = self.permission_selected.saturating_sub(1);
                    self.permission_detail_scroll = 0;
                }
                KeyAction::GrantNext => {
                    self.permission_selected =
                        (self.permission_selected + 1).min(rows.len().saturating_sub(1));
                    self.permission_detail_scroll = 0;
                }
                KeyAction::GrantPageUp => {
                    self.permission_detail_scroll = self.permission_detail_scroll.saturating_sub(3)
                }
                KeyAction::GrantPageDown => {
                    self.permission_detail_scroll = self.permission_detail_scroll.saturating_add(3)
                }
                KeyAction::Revoke if press && !rows.is_empty() && !self.busy => {
                    return Some("/permissions-revoke".into());
                }
                KeyAction::Revoke if self.busy => {
                    self.notify("Revoke grants when the turn finishes")
                }
                _ => {}
            }
            return None;
        }
        let session = panel.session.as_ref()?;
        let max = panel.rows().len().saturating_sub(1);
        match action {
            KeyAction::GrantPrevious => panel.index = panel.index.saturating_sub(1),
            KeyAction::GrantNext => panel.index = (panel.index + 1).min(max),
            KeyAction::GrantPageUp => panel.index = panel.index.saturating_sub(5),
            KeyAction::GrantPageDown => panel.index = (panel.index + 5).min(max),
            KeyAction::GrantApply if press && panel.tab == Tab::Review => {
                if panel.choosing {
                    return Some(format!("/permissions {}", panel.reviewer_command()));
                }
                let settings = session.settings();
                let action = match panel.index {
                    0 if settings.mode == PermissionMode::Auto => "explicit",
                    0 => "auto",
                    1 => "reviewer",
                    2 => {
                        panel.begin_edit(settings);
                        return None;
                    }
                    _ if settings.unrestricted_shell => "shell ask",
                    _ => {
                        panel.confirm = Some(Confirm::HostShell);
                        return None;
                    }
                };
                return Some(format!("/permissions {action}"));
            }
            KeyAction::Revoke if press && panel.tab == Tab::History => {
                session.clear();
                panel.index = 0;
                panel.message = "Review history cleared".into();
            }
            _ => {}
        }
        None
    }
}
