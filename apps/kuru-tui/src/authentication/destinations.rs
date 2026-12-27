//! Private operational authority. Never export this with conversation history.

use std::{
    collections::BTreeSet,
    ffi::OsStr,
    io::{ErrorKind, Read},
    sync::Arc,
};

use anyhow::{Context, Result, ensure};
use kuru_connectors::ContextDestination;
use kuru_memory::MemoryStore;
use kuru_platform::fs::{Directory, regular_file_info};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::trust::{hex, is_lower_hex, lock, private_child, publish};

// Same bound as checked publication's uncertain-write reconciliation.
const LIMIT: usize = 64 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: u8,
    project: String,
    initial: Option<String>,
    approved: BTreeSet<String>,
}

#[derive(Clone)]
pub(crate) struct Destinations {
    data: Arc<Directory>,
    project: String,
}

#[derive(Clone, Copy)]
pub(super) enum Decision {
    Open { empty: bool },
    Login { first: bool },
    Confirm,
}

#[derive(Default)]
pub(super) struct Access {
    pub known: bool,
    /// Only the creator of the empty record gets this one-use opportunity.
    pub reserved: bool,
}

/// Inherited records never get the empty-project exception. A first visit
/// without an explicit decision leaves the parent unapproved.
pub(crate) async fn parent(
    data: Arc<Directory>,
    parent: &kuru_memory::project::ParentDirectory,
    destination: &ContextDestination,
    action: kuru_runtime::ParentDecision,
) -> Result<bool> {
    let instance = parent.instance().context("parent identity unavailable")?;
    disclosed(data, parent.scope(), instance, destination, action).await
}

pub(crate) async fn personal(
    data: Arc<Directory>,
    project: &str,
    store: &kuru_memory::project::PersonalSelection,
    destination: &ContextDestination,
    action: kuru_runtime::DestinationDecision,
) -> Result<bool> {
    // A previous answer for this person in a different project, or a
    // project-only login, confers no permission to send these records.
    let scope = format!("{project}/{}", store.scope());
    disclosed(data, &scope, store.instance(), destination, action).await
}

async fn disclosed(
    data: Arc<Directory>,
    scope: &str,
    instance: &str,
    destination: &ContextDestination,
    action: kuru_runtime::DestinationDecision,
) -> Result<bool> {
    let store = Destinations::new(data, scope, instance);
    let decision = match action {
        kuru_runtime::DestinationDecision::Check => Decision::Open { empty: false },
        kuru_runtime::DestinationDecision::Approve => Decision::Confirm,
    };
    store.recognizes(destination, decision).await
}

impl Destinations {
    pub(crate) fn project(data: Arc<Directory>, scope: &str, memory: &MemoryStore) -> Result<Self> {
        Ok(Self::new(data, scope, memory.store_instance(scope)?))
    }

    /// An unattended worker may only reuse a decision for this exact store.
    pub(crate) async fn approved(&self, recipient: &ContextDestination) -> Result<bool> {
        self.recognizes(recipient, Decision::Open { empty: false })
            .await
    }

    pub(super) async fn recognizes(
        &self,
        recipient: &ContextDestination,
        decision: Decision,
    ) -> Result<bool> {
        let key = recipient
            .approval_key(&self.project)
            .context("no external recipient")?;
        Ok(self.check_key(Some(key), decision).await?.known)
    }

    pub(super) fn new(data: Arc<Directory>, scope: &str, instance: &str) -> Self {
        Self {
            data,
            project: hex(&Sha256::digest(format!(
                "kuru/project/v1/{instance}/{scope}"
            ))),
        }
    }

    pub(super) async fn check(&self, account: Option<&str>, decision: Decision) -> Result<Access> {
        let destination =
            account.map(|account| ContextDestination::account_key(&self.project, account));
        self.check_key(destination, decision).await
    }

    async fn check_key(&self, destination: Option<[u8; 32]>, decision: Decision) -> Result<Access> {
        let destination = destination.map(|key| hex(&key));
        let store = self.clone();
        tokio::task::spawn_blocking(move || store.update(destination, decision))
            .await
            .context("project account check did not finish")?
    }

    fn update(&self, destination: Option<String>, decision: Decision) -> Result<Access> {
        self.data.revalidate()?;
        let directory = private_child(&self.data, OsStr::new("destinations"))?;
        let _lock = lock(&directory, OsStr::new(&format!("{}.lock", self.project)))?;
        let name = format!("{}.json", self.project);
        let name = OsStr::new(&name);
        let existing = read(&directory, name)?;
        let missing = existing.is_none();
        let mut record = existing.unwrap_or_else(|| Record {
            version: 1,
            project: self.project.clone(),
            initial: None,
            approved: BTreeSet::new(),
        });
        ensure!(
            record.version == 1
                && record.project == self.project
                && record
                    .initial
                    .iter()
                    .chain(&record.approved)
                    .all(|id| id.len() == 64 && is_lower_hex(id)),
            "project account record does not match this store"
        );
        let mut access = Access::default();
        let mut changed = false;
        let first = match decision {
            Decision::Open { empty } => missing && empty,
            Decision::Login { first } => {
                first && !missing && record.initial.is_none() && record.approved.is_empty()
            }
            Decision::Confirm => false,
        };
        if first {
            access.reserved = destination.is_none();
            record.initial.clone_from(&destination);
            changed = true;
        }
        if let Some(destination) = destination {
            access.known = record.initial.as_ref() == Some(&destination)
                || record.approved.contains(&destination);
            if !access.known && matches!(decision, Decision::Confirm) {
                record.approved.insert(destination);
                access.known = true;
                changed = true;
            }
        }
        if changed {
            let bytes = serde_json::to_vec(&record)?;
            ensure!(bytes.len() <= LIMIT, "project account record is full");
            publish(&directory, name, &bytes)?;
        }
        directory.revalidate()?;
        self.data.revalidate()?;
        Ok(access)
    }
}

fn read(directory: &Directory, name: &OsStr) -> Result<Option<Record>> {
    let file = match directory.read(name) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    ensure!(
        regular_file_info(&file)?.len <= LIMIT as u64,
        "project account record too large"
    );
    let mut bytes = Vec::new();
    (&file).take(LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= LIMIT, "project account record too large");
    directory.verify(name, &file)?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| anyhow::anyhow!("invalid project account record"))
}

/// Check committed counts at a single main revision. A cold signed-out
/// terminal subsequently creates its own empty session and initial state.
/// A second session or any published history consumes that opportunity.
pub(super) async fn empty(memory: &MemoryStore, after_open: bool) -> Result<bool> {
    let export = memory.begin_active_export().await?;
    let counts = export.provenance();
    Ok(counts.message_count == 0
        && counts.context_summary_count == 0
        && counts.context_cursor_count == 0
        && counts.public_turn_count == 0
        && counts.session_catalog_count == u64::from(after_open)
        && (after_open || counts.state_count == 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn initial_pair_and_confirmations_are_distinct_and_store_bound() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let root = tempfile::tempdir()?;
            let data = Arc::new(Directory::ensure_private(&root.path().join("data"))?);
            let history = Destinations::new(data.clone(), "first project", "instance");
            let cold = Decision::Open { empty: true };
            let reopen = Decision::Open { empty: false };
            let initial = Some("first-account-marker");
            let other = Some("different-account-marker");
            assert!(history.check(initial, cold).await?.known);
            assert!(history.check(initial, reopen).await?.known);
            assert!(!history.check(other, cold).await?.known);
            assert!(!history.check(other, reopen).await?.known);
            assert!(history.check(other, Decision::Confirm).await?.known);
            for id in [initial, other] {
                let same = Destinations::new(data.clone(), "first project", "instance");
                assert!(same.check(id, reopen).await?.known);
                for (scope, instance) in [("first project", "restored"), ("other", "instance")] {
                    let different = Destinations::new(data.clone(), scope, instance);
                    assert!(!different.check(id, reopen).await?.known);
                }
            }
            let directory = private_child(&data, OsStr::new("destinations"))?;
            let file = format!("{}.json", history.project);
            let mut body = String::new();
            directory
                .read(OsStr::new(&file))?
                .read_to_string(&mut body)?;
            assert!(!body.contains("account-marker"));
            let record: Record = serde_json::from_str(&body)?;
            assert!(record.initial.is_some());
            assert_eq!(record.approved.len(), 1);
            publish(&directory, OsStr::new(&file), b"truncated")?;
            assert!(history.check(initial, cold).await.is_err());
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn exact_api_recipient_and_store_are_required_for_reuse() -> Result<()> {
        kuru_memory::test_support::closing(async {
            use kuru_connectors::{Provider, ResponsesProvider};
            let root = tempfile::tempdir()?;
            let data = Arc::new(Directory::ensure_private(&root.path().join("data"))?);
            let record = |scope, instance| Destinations::new(data.clone(), scope, instance);
            let route = |base, key| {
                ResponsesProvider::new(base, key)?
                    .destination()
                    .context("recipient")
            };
            let first = route("https://example.test/first", "FIRST")?;
            let other = route("https://example.test/other", "FIRST")?;
            let history = record("project", "store");
            assert!(!history.approved(&first).await?);
            assert!(
                history
                    .recognizes(&first, Decision::Open { empty: true })
                    .await?
            );
            assert!(
                history
                    .approved(&route("https://example.test/first/", "SECOND")?)
                    .await?
            );
            assert!(!history.approved(&other).await?);
            assert!(history.recognizes(&other, Decision::Confirm).await?);
            for recipient in [&first, &other] {
                assert!(record("project", "store").approved(recipient).await?);
                assert!(!record("project", "replacement").approved(recipient).await?);
                assert!(!record("other", "store").approved(recipient).await?);
            }
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn only_one_new_terminal_can_claim_the_initial_destination() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let root = tempfile::tempdir()?;
            let data = Arc::new(Directory::ensure_private(&root.path().join("data"))?);
            let first = Destinations::new(data.clone(), "project", "instance");
            let second = Destinations::new(data.clone(), "project", "instance");
            let cold = Decision::Open { empty: true };
            assert!(first.check(None, cold).await?.reserved);
            assert!(!second.check(None, cold).await?.reserved);
            assert!(!second.check(Some("B"), cold).await?.known);
            assert!(
                first
                    .check(Some("A"), Decision::Login { first: true })
                    .await?
                    .known
            );
            assert!(
                !second
                    .check(Some("B"), Decision::Login { first: true })
                    .await?
                    .known
            );
            let directory = private_child(&data, OsStr::new("destinations"))?;
            let _lease = lock(&directory, OsStr::new(&format!("{}.lock", first.project)))?;
            assert!(second.check(Some("B"), Decision::Confirm).await.is_err());
            Ok(())
        })
        .await
    }
}
