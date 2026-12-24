//! Human edits are selected before opening any store. Omit --text to
//! keep private wording out of argv and shell history.
use super::*;
use kuru_memory::{ProfileKind, ProfileValue};

#[derive(Debug, clap::Args)]
pub struct Input {
    /// Entry kind, one of fact, preference or request.
    #[arg(long, value_parser=kind)]
    kind: ProfileKind,
    /// Entry wording up to 4096 bytes. Omit to read piped UTF-8 input.
    #[arg(long, allow_hyphen_values = true)]
    text: Option<String>,
}

fn kind(value: &str) -> Result<ProfileKind, String> {
    serde_json::from_value(serde_json::Value::String(value.into()))
        .map_err(|_| "choose fact, preference or request".into())
}

impl Input {
    fn value(&self) -> Result<ProfileValue> {
        let value = ProfileValue {
            kind: self.kind,
            text: self.text.clone().context("missing profile text")?,
        };
        value.validate()?;
        Ok(value)
    }
}

#[derive(Debug, Subcommand)]
pub enum ProfileAction {
    /// Show current entries and private suggestions, newest first.
    List {
        /// Number of entries to return, from 1 through 50.
        #[arg(long, default_value_t = 20)]
        limit: usize,
        /// Continue with the previous page's next cursor.
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Add a confirmed entry. This can initialize the personal store.
    Add {
        #[command(flatten)]
        input: Input,
    },
    /// Correct a current entry. Earlier wording stays in history.
    Correct {
        /// The entry's sequence from profile list.
        sequence: i64,
        #[command(flatten)]
        input: Input,
    },
    /// Forget a current entry or discard a suggestion. History is retained.
    Forget {
        /// The entry's sequence from profile list.
        sequence: i64,
    },
}

impl ProfileAction {
    pub(in crate::cli) async fn prepare(&mut self) -> Result<Option<crate::headless::RunSignal>> {
        let mut signal = None;
        if let Self::Add { input } | Self::Correct { input, .. } = self {
            if input.text.is_none() {
                ensure!(
                    !io::stdin().is_terminal(),
                    "supply --text or pipe profile wording to stdin"
                );
                let (text, pending) = crate::headless::read_input(None).await?;
                input.text = Some(text);
                signal = Some(pending);
            }
            input.value()?;
        }
        Ok(signal)
    }

    pub(super) async fn run(&self, memory: &PersonalStore) -> Result<()> {
        let (result, receipt) = match self {
            Self::List { limit, cursor } => {
                let page = memory
                    .profile(*limit, cursor.as_deref().map(memory_cursor).transpose()?)
                    .await?;
                return json(serde_json::json!({
                    "revision":page.revision, "total":page.total,
                    "entries":page.entries, "next":next_memory_cursor(page.next)?,
                }))
                .await;
            }
            Self::Add { input } => (
                memory.add_profile(input.value()?).await,
                serde_json::json!({"added":true}),
            ),
            Self::Correct { sequence, input } => (
                memory.correct_profile(*sequence, input.value()?).await,
                serde_json::json!({"corrected":sequence}),
            ),
            Self::Forget { sequence } => (
                memory.forget_profile(*sequence).await,
                serde_json::json!({"removed":sequence}),
            ),
        };
        // The CLI opens one fresh attachment for exactly this mutation. A
        // dropped reply must never cause an automatic second addition.
        if let Err(error) = result
            && memory.reconcile().await? != Some(true)
        {
            return Err(error);
        }
        json(receipt).await
    }
}
