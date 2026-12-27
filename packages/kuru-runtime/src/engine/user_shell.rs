//! A direct foreground command produces a public user entry without starting
//! a turn, running actor hooks, or writing literal composer prompt history.

use super::{ApprovalSender, CancellationToken, Harness, Message, SessionTurnCheckpoint};
use anyhow::{Context, Result, ensure};
use kuru_connectors::{project_text, truncate_tool_output};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug)]
pub struct UserShellEvidence {
    pub node_id: String,
    pub text: String,
    pub exit_code: Option<i32>,
}

#[derive(Deserialize)]
struct Capture {
    kuru_shell: Option<String>,
    exit_code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Capture {
    fn evidence(&self, command: &str) -> String {
        // Limit each projected field independently, including the command.
        // Preserve line breaks without emitting console control sequences.
        let field = |value: &str| {
            truncate_tool_output(value, 8192)
                .replace(|c: char| c.is_control() && !matches!(c, '\n' | '\t'), " ")
        };
        let exit = self
            .exit_code
            .map_or_else(|| "signal".to_owned(), |code| code.to_string());
        let note = self
            .kuru_shell
            .as_ref()
            .map_or_else(String::new, |value| format!(" · {value}"));
        format!(
            "User shell command · exit {exit}{note}\n$ {}\nstdout\n{}\nstderr\n{}",
            field(command),
            field(&self.stdout),
            field(&self.stderr)
        )
    }
}

impl Harness {
    /// Run a single explicit user command. A cancelled caller gets no new
    /// history entry. After the command returns, settle the write even if
    /// cancellation arrives so a completed effect retains its evidence.
    pub async fn run_user_shell(
        &mut self,
        command: &str,
        cancellation: &CancellationToken,
        approval: Option<&ApprovalSender>,
    ) -> Result<Option<UserShellEvidence>> {
        ensure!(!command.trim().is_empty(), "Enter a shell command");
        let driver = self.driver_work(cancellation)?;
        self.recover_aborted_turn().await?;
        self.reconcile().await?;
        let namespace = self.checked_transcript_key()?;
        let occurrence_id = Uuid::new_v4().to_string();
        let node_id = kuru_memory::public_shell_evidence_node_id(&self.session.id, &occurrence_id)?;
        let filtered = project_text(command).context("Shell command could not be filtered")?;
        let Some(output) = self
            .tools
            .execute_user_shell(
                command,
                approval,
                driver.hold.clone(),
                cancellation.cancelled(),
            )
            .await?
        else {
            return Ok(None);
        };
        // The shell path already filtered both complete streams independently.
        let capture: Capture = serde_json::from_str(&output)
            .context("Shell finished but its result could not be read")?;
        let text = capture.evidence(&filtered);
        self.memory.checkpoint_session_turn(
            &namespace,
            &self.session.id,
            &[Message::text("user", &text)],
            &[],
            &SessionTurnCheckpoint::ShellEvidence {
                expected_generation: self.session.lifecycle_generation,
                occurrence_id,
            },
        ).await.context("Shell finished but saving its result is unconfirmed. Check its effects before running again")?;
        Ok(Some(UserShellEvidence {
            node_id,
            text,
            exit_code: capture.exit_code,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::Capture;

    #[test]
    fn user_shell_evidence_preserves_each_bounded_field_as_literal_text() {
        let value = format!(
            "\u{1b}head{}[REDACTED:recognized-secret]tail",
            "日".repeat(9000)
        );
        let text = Capture {
            kuru_shell: None,
            exit_code: None,
            stdout: value.clone(),
            stderr: value.clone(),
        }
        .evidence(&value);
        assert!(text.starts_with("User shell command · exit signal"));
        assert_eq!(text.matches("head").count(), 3);
        assert_eq!(text.matches("[truncated]").count(), 3);
        assert_eq!(text.matches("[REDACTED:recognized-secret]tail").count(), 3);
        assert!(!text.contains('\u{1b}'));
        assert!(text.len() <= 3 * 8192 + 64);
    }
}
