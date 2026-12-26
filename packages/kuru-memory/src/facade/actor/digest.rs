//! The runtime sees wording to summarize, but cannot replace links, the
//! source revision, the participant or the destination on publication.
use super::*;
use crate::{
    PersonalCandidate,
    store::digests::{Window, Write},
};
use kuru_core::{ActorPhase, DigestTrigger};

pub struct DigestDraft {
    grant: Arc<NamespaceGrant>,
    project_branch: String,
    personal_instance: Option<String>,
    namespace: String,
    above: u16,
    window: Window,
}

impl DigestDraft {
    pub fn records(&self) -> &[(i64, String)] {
        &self.window.records
    }
}

impl MemoryStore {
    async fn digest_window(&self, namespace: &str, above: u16) -> Result<Option<Window>> {
        match &self.backend {
            Backend::Local(store) => store.digest_window(namespace, above).await,
            Backend::Remote(remote) => match remote
                .call(ViewOperation::DigestWindow {
                    namespace: namespace.into(),
                    above,
                })
                .await?
            {
                ServiceValue::DigestWindow(window) => Ok(window.map(|w| *w)),
                _ => bail!("wrong digest source response"),
            },
        }
    }

    async fn write_digest(&self, write: Write) -> Result<()> {
        match &self.backend {
            Backend::Local(store) => store.write_digest(write).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(
                    remote
                        .call(ViewOperation::Consolidate {
                            write: Box::new(write),
                        })
                        .await?,
                )
            }
        }
    }
}

impl ActorMemory {
    /// A checked finding may trigger selection. Never expand the ordinary
    /// note grant, and never fall back to project rows for a personal part.
    pub async fn prepare_digest(
        &self,
        finding: Option<&str>,
        personal: Option<(&PersonalAccess, Option<&PersonalCandidate>)>,
    ) -> Result<Option<DigestDraft>> {
        let Some(policy) = self.grant.digests() else {
            return Ok(None);
        };
        let above = match &policy.trigger {
            DigestTrigger::Count { above } => *above,
            DigestTrigger::Findings { codes }
                if codes.iter().any(|code| Some(code.as_str()) == finding) =>
            {
                1
            }
            DigestTrigger::Findings { .. } => return Ok(None),
        };
        ensure!(
            self.grant.request().phase == ActorPhase::Dream && self.view() != "main",
            "a digest needs its own dream candidate"
        );
        let (view, namespace, personal_instance) = if self.grant.personal_notes() {
            let Some((access, branch)) = personal else {
                return Ok(None);
            };
            let owner = access.checked_view(&self.store)?;
            access.check().await?;
            let namespace = owner
                .namespace(
                    self.grant.storage_mode(),
                    self.personal_location(None, false)?,
                )
                .await?;
            let view = match branch {
                Some(branch) => branch.checked_view(owner, self.view())?,
                None => owner.store.clone(),
            };
            (view, namespace, Some(owner.instance()?.to_owned()))
        } else {
            (
                self.store.clone(),
                self.grant.notes_namespace().to_owned(),
                None,
            )
        };
        let Some(window) = view.digest_window(&namespace, above).await? else {
            return Ok(None);
        };
        Ok(Some(DigestDraft {
            grant: self.grant.clone(),
            project_branch: self.view().into(),
            personal_instance,
            namespace,
            above,
            window,
        }))
    }

    pub async fn record_digest(
        &self,
        draft: DigestDraft,
        dream: &str,
        text: &str,
        personal: Option<(&PersonalAccess, &mut PersonalCandidate)>,
    ) -> Result<()> {
        use std::time::{SystemTime, UNIX_EPOCH};
        let request = self.grant.request();
        ensure!(
            Arc::ptr_eq(&self.grant, &draft.grant)
                && self.view() == draft.project_branch
                && !text.trim().is_empty()
                && text.len() <= 8192,
            "digest belongs to another dream or has invalid text"
        );
        let write = Write {
            namespace: draft.namespace,
            history: crate::MessageNamespace {
                history_scope: request.scope.into(),
                stream: crate::MessageStream::History {
                    mode: self.grant.storage_mode(),
                    owner: request.actor.into(),
                },
            },
            session: request.session.into(),
            dream: dream.into(),
            recorded_at_unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)?
                .as_millis()
                .try_into()?,
            above: draft.above,
            selection: draft.window.selection,
            text: text.into(),
        };
        if let Some(instance) = draft.personal_instance {
            let (access, branch) = personal.context("personal digest destination unavailable")?;
            let owner = access.checked_view(&self.store)?;
            ensure!(
                owner.instance()? == instance,
                "the personal digest destination changed"
            );
            let view = branch
                .checked_view(owner, self.view())?
                .with_provenance(self.personal_writer()?.clone());
            access.check().await?;
            let result = view.write_digest(write).await;
            branch.resolve(owner, result).await
        } else {
            self.store.write_digest(write).await
        }
    }
}
