//! Ephemeral presentation only. Keep authorization URLs, codes and account
//! identifiers out of the transcript, selection targets and diagnostics.

use super::{CommandId, KeyAction, KeyCode, KeyEvent, View, commands, watch};
use crate::authentication::session::{Account, Action, Feedback, Gate};

#[derive(Clone, Default)]
pub(super) struct Panel {
    gate: Gate,
    message: String,
    guide: Option<watch::Receiver<String>>,
    target: Option<String>,
    pub reviewing: bool,
    share: bool,
    confirm: bool,
    draft_held: bool,
    editing_command: bool,
}

impl std::fmt::Debug for Panel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Account panel").field(&self.gate).finish()
    }
}

impl Panel {
    pub(super) fn ready(&self) -> bool {
        self.gate == Gate::Ready && self.guide.is_none()
    }

    pub(super) fn refresh_guide(&mut self) -> bool {
        if let Some(guide) = &mut self.guide
            && guide.has_changed().unwrap_or(false)
        {
            guide.borrow_and_update();
            return true;
        }
        false
    }

    pub(super) fn review_details(&self) -> Option<(&str, bool)> {
        self.reviewing
            .then_some((self.target.as_deref()?, self.share))
    }

    pub(super) fn text(&self, keys: &super::Keys) -> Option<String> {
        let mut lines = Vec::new();
        if self.reviewing
            && let Some(target) = &self.target
        {
            lines.push(format!(
                "Share this project's conversations and memory with ChatGPT account {target}?"
            ));
            lines.push(if keys.changed(super::KeyContext::Account) {
                format!(
                    "{} · {} · {} · {}",
                    keys.option(KeyAction::Withhold, if self.share { "No" } else { "[No]" }),
                    keys.option(KeyAction::Share, if self.share { "[Yes]" } else { "Yes" }),
                    keys.option(KeyAction::AcceptAccount, "to confirm"),
                    keys.option(KeyAction::DeclineAccount, "declines")
                )
            } else if self.share {
                "← No    [Yes] · Enter to confirm · Esc declines".into()
            } else {
                "[No]    Yes → · Enter to confirm · Esc declines".into()
            });
        }
        if let Some(guide) = &self.guide {
            lines.push(guide.borrow().clone());
        }
        if !self.message.is_empty() {
            lines.push(self.message.clone());
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    pub(super) fn review_key(&mut self, action: KeyAction, visible: bool) -> Option<String> {
        match action {
            KeyAction::Share if visible => self.share = true,
            KeyAction::Withhold => self.share = false,
            KeyAction::DeclineAccount | KeyAction::AcceptAccount => {
                self.reviewing = false;
                self.confirm = visible && self.share && action == KeyAction::AcceptAccount;
                self.share = false;
                if self.confirm {
                    return Some("/auth".into());
                }
                self.message = "Sharing declined. Nothing sent. Use /auth to review.".into();
            }
            _ => {}
        }
        None
    }
}

pub(super) enum Control {
    Handled,
    Run(Account, Action, watch::Sender<String>),
}

impl View {
    pub(super) fn account_feedback(&mut self, feedback: Feedback) {
        self.account.guide = None;
        self.account.message = feedback.message;
        if let Some(gate) = feedback.gate {
            self.targets.account_review = false;
            self.account.gate = gate;
            self.account.target = feedback.review;
            self.account.reviewing = self.account.target.is_some();
            self.account.share = false;
        }
        if let Some(models) = feedback.models {
            self.models = models;
        }
    }

    pub(super) fn sends_context(&self) -> bool {
        !self.input.trim().is_empty() && !self.input.starts_with(['/', '!'])
            || self.command_registry.custom(&self.input).is_some()
            || super::mcp_input::prompt_args(&self.input).is_some()
            || commands::parse(&self.input).is_some_and(|command| {
                matches!(
                    command.id,
                    CommandId::Dream | CommandId::Retry | CommandId::Compact
                )
            })
    }

    pub(super) fn hold_for_login(&mut self) -> bool {
        if self.account.ready() || !self.sends_context() {
            return false;
        }
        let guidance = match self.account.gate {
            Gate::Ready => return false,
            Gate::SignedOut => "Signed out of ChatGPT. Type /login",
            Gate::Review => "Sharing paused. Type /auth",
            Gate::Catalog => "Model listing unavailable. Type /model",
        };
        self.account.draft_held = true;
        self.account.message = format!("{guidance} to continue. Your draft will stay here.");
        true
    }

    pub(super) fn account_key(&mut self, key: KeyEvent) -> bool {
        if self.account.draft_held
            && !self.busy
            && self.saved_input.is_none()
            && key.code == KeyCode::Char('/')
            && key.modifiers.is_empty()
        {
            self.saved_input = Some((
                (
                    std::mem::take(&mut self.input),
                    std::mem::take(&mut self.cursor),
                    std::mem::take(&mut self.paste_chips),
                ),
                std::mem::take(&mut self.edits),
            ));
            self.account.editing_command = true;
            self.command_completion = None;
        }
        self.account.draft_held = false;
        if self.account.editing_command && self.keys.matches(KeyAction::Cancel, key) {
            self.restore_account_draft();
            return true;
        }
        if !self.account.message.is_empty() {
            self.account.message.clear();
        }
        false
    }

    fn restore_account_draft(&mut self) {
        if std::mem::take(&mut self.account.editing_command)
            && let Some(((text, cursor, chips), edits)) = self.saved_input.take()
        {
            self.input = text;
            self.cursor = cursor;
            self.paste_chips = chips;
            self.edits = edits;
            self.command_completion = None;
        }
    }

    pub(super) async fn account_control(
        &mut self,
        command: Option<commands::CommandRequest<'_>>,
        account: Option<&Account>,
    ) -> Option<Control> {
        use CommandId::{Auth, Login, Logout, Model};
        self.restore_account_draft();
        let command = command?;
        if !matches!(command.id, Auth | Login | Logout)
            && !(command.id == Model
                && self.account.gate == Gate::Catalog
                && command.args.is_empty())
        {
            return None;
        }
        let Some(account) = account else {
            self.notify("Account commands require a private Kuru data directory");
            return Some(Control::Handled);
        };
        let action = match (command.id, command.args) {
            (Auth, "") if std::mem::take(&mut self.account.confirm) => Action::Confirm,
            (Auth, "") => {
                self.account.message = account.status().await;
                self.targets.account_review = false;
                self.account.reviewing = !self.busy && self.account.target.is_some();
                return Some(Control::Handled);
            }
            (Login, "" | "--device" | "--no-browser") => Action::Login {
                device: command.args == "--device",
                no_browser: command.args == "--no-browser",
            },
            (Logout, "") => Action::Logout,
            (Model, "") => Action::Catalog,
            _ => {
                let spec = commands::BUILT_INS
                    .iter()
                    .find(|spec| spec.id == command.id)?;
                self.account.message = format!("Usage: {}", spec.usage);
                return Some(Control::Handled);
            }
        };
        if self.busy {
            self.notify("Wait for current work to finish before changing sign-in");
            return Some(Control::Handled);
        }
        let (tx, rx) = watch::channel(
            match action {
                Action::Login { .. } => "Starting ChatGPT login…",
                Action::Logout => "Signing out of ChatGPT…",
                Action::Confirm => "Checking project sharing…",
                Action::Catalog => "Listing subscription models…",
            }
            .to_owned(),
        );
        self.account.message.clear();
        self.account.guide = Some(rx);
        Some(Control::Run(account.clone(), action, tx))
    }
}
