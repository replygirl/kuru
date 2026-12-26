//! Additional routes are dormant until an actor actually needs them.
//! Only the local terminal future can supply a new project decision.
use anyhow::{Context, Result, ensure};
use futures::future::BoxFuture;
use kuru_connectors::{Provider, provider_for_private_state};
use kuru_core::Config;
use kuru_platform::fs::{Directory, DirectoryExclusion};
use kuru_runtime::{Harness, ProviderRoutes};
use std::sync::Arc;
use tokio::sync::{Mutex, mpsc, oneshot};

use super::destinations::{Decision, Destinations};
use crate::headless::DestinationRefusal;

struct Connections {
    exclusion: Arc<DirectoryExclusion>,
    project: Destinations,
}

pub(crate) fn bind(
    harness: &mut Harness,
    data: Arc<Directory>,
    exclusion: Arc<DirectoryExclusion>,
) -> Result<()> {
    if harness.config.has_provider_routes() {
        let project =
            Destinations::project(data, &harness.workspace_project().scope(), harness.memory())?;
        harness.use_provider_routes(Arc::new(Connections { exclusion, project }));
    }
    Ok(())
}

pub(crate) struct Review {
    pub target: String,
    pub confirm: oneshot::Sender<bool>,
}

struct Local {
    sender: mpsc::Sender<Review>,
    // Only one complete choice may be visible. A decline ends this
    // operation's review even if multiple actors requested the same route.
    declined: Mutex<bool>,
}

tokio::task_local! {static REVIEW: Option<Arc<Local>>;}

pub(crate) fn scoped<F: Future>(
    sender: Option<mpsc::Sender<Review>>,
    work: F,
) -> impl Future<Output = F::Output> {
    let local = sender.map(|sender| {
        Arc::new(Local {
            sender,
            declined: Mutex::new(false),
        })
    });
    REVIEW.scope(local, work)
}

impl ProviderRoutes for Connections {
    fn open<'a>(
        &'a self,
        config: &'a Config,
        name: &'a str,
        actor: &'a str,
    ) -> BoxFuture<'a, Result<Arc<dyn Provider>>> {
        Box::pin(async move {
            let mut selected = config.clone();
            name.clone_into(&mut selected.provider);
            let connector = provider_for_private_state(&selected, self.exclusion.clone()).await?;
            let recipient = connector
                .destination()
                .context("provider destination unavailable")?;
            if recipient.is_local() {
                return Ok(connector);
            }
            let local = REVIEW.try_with(Clone::clone).ok().flatten();
            let mut declined = if let Some(scope) = &local {
                Some(scope.declined.lock().await)
            } else {
                None
            };
            if !self.project.approved(&recipient).await? {
                let (Some(scope), Some(declined)) = (&local, declined.as_deref_mut()) else {
                    return Err(DestinationRefusal::Provider.error());
                };
                ensure!(!*declined, "sharing declined for this operation");
                connector.check_local_identity().await?;
                let (confirm, answer) = oneshot::channel();
                let target = format!("{} · {name} · {}", actor.escape_debug(), recipient.label());
                scope
                    .sender
                    .send(Review { target, confirm })
                    .await
                    .map_err(|_| anyhow::anyhow!("local sharing review closed"))?;
                *declined = !answer.await.unwrap_or(false);
                ensure!(!*declined, "sharing declined. Nothing sent to {name}");
                connector.check_local_identity().await?;
                ensure!(
                    connector.destination().as_ref() == Some(&recipient)
                        && self
                            .project
                            .recognizes(&recipient, Decision::Confirm)
                            .await?,
                    "provider approval unavailable"
                );
            }
            Ok(connector)
        })
    }
}
