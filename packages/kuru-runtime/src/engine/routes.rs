//! Selected connections are project-bound. Share a connector and catalog
//! across actors only after the application has admitted that recipient.
use super::*;
use futures::future::BoxFuture;
mod chain;
pub(crate) use chain::ChainCall;
pub(super) use chain::Movement;

pub trait ProviderRoutes: Send + Sync {
    /// Build a connection and check project disclosure before network I/O.
    fn open<'a>(
        &'a self,
        config: &'a Config,
        provider: &'a str,
        actor: &'a str,
    ) -> BoxFuture<'a, Result<Arc<dyn Provider>>>;
}

struct Connection {
    connector: Arc<dyn Provider>,
    models: Vec<ModelInfo>,
}

pub(super) struct Routes {
    factory: Arc<dyn ProviderRoutes>,
    by_name: BTreeMap<String, OnceCell<Connection>>,
    positions: Mutex<chain::Positions>,
}

/// Preserve the application's typed refusal through partial deliberation,
/// consultation, dreams and the headless exit projection.
#[derive(Debug)]
pub(super) struct Blocked {
    pub(super) actor: String,
    pub(super) provider: String,
}

impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} cannot use assigned provider {}",
            self.actor, self.provider
        )
    }
}

impl Harness {
    pub fn use_provider_routes(&mut self, factory: Arc<dyn ProviderRoutes>) {
        let by_name = self
            .config
            .assigned_providers()
            .into_iter()
            .filter(|name| *name != self.config.provider)
            .map(|name| (name.to_owned(), OnceCell::new()))
            .collect();
        self.routes = Some(Box::new(Routes {
            factory,
            by_name,
            positions: Mutex::default(),
        }));
    }

    pub(super) async fn actor_route(
        &self,
        selection: &PartModel,
    ) -> Result<(Arc<dyn Provider>, ModelMetadata)> {
        let name = &selection.provider;
        let choice = &selection.choice;
        let routes = self
            .routes
            .as_deref()
            .context("provider routing unavailable")?;
        let cell = routes
            .by_name
            .get(name)
            .context("unconfigured provider assignment")?;
        let entry = cell
            .get_or_try_init(|| async {
                let connector = routes
                    .factory
                    .open(&self.config, name, &selection.id)
                    .await?;
                let models = connector.models().await?;
                Ok::<_, anyhow::Error>(Connection { connector, models })
            })
            .await?;
        choice.validate_effort(&entry.models)?;
        let metadata = self.metadata_on(name, &choice.model, &entry.models)?;
        Ok((entry.connector.clone(), metadata))
    }

    /// A separate disclosure of parent or personal memory follows only
    /// the exact approved recipient. Never open a connection merely to test
    /// this grant or substitute the project's default for a missing one.
    pub(crate) fn actor_recipient(
        &self,
        grant: &kuru_core::visibility::NamespaceGrant,
        topology: &Topology,
    ) -> Option<kuru_connectors::ContextDestination> {
        if !self.config.has_provider_routes() {
            return self.provider.destination();
        }
        let request = grant.request();
        let selection = models::resolve_for_phase(
            &self.config,
            &self.profile,
            topology,
            request.actor,
            request.phase,
        )
        .ok()?;
        let name = self
            .chain_index(&self.operation_id, request.actor)
            .and_then(|index| self.config.provider_chain.as_ref()?.get(index))
            .map_or(&selection.provider, |entry| &entry.provider);
        if *name == self.config.provider {
            return self.provider.destination();
        }
        self.routes
            .as_ref()?
            .by_name
            .get(name)?
            .get()?
            .connector
            .destination()
    }
}

pub(crate) fn blocks_dispatch(error: &anyhow::Error) -> bool {
    error.is::<Blocked>()
        || error.is::<chain::Exhausted>()
        || error.is::<crate::actor::AccountingFailure>()
}
