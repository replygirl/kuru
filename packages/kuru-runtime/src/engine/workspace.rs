//! Advisory checkout names. Every launch still rechecks the actual workspace
//! and the exact catalog row through the session driver.
use super::{MemoryStore, Project, Result, Serialize, SessionCatalogRecord};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct SessionWorkspace {
    pub directory: String,
    pub checkout: String,
    pub status: WorkspaceStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceStatus {
    Available,
    Moved,
    Unavailable,
}

impl SessionWorkspace {
    fn resolve(memory: &MemoryStore, project: &Project, row: &SessionCatalogRecord) -> Self {
        let origin = row.workspace_origin.as_deref();
        let started = match origin {
            Some(saved) => saved.started_in().ok(),
            None => Some(project.memory_path().to_owned()),
        };
        let located = memory.session_workspace(project, row).ok();
        let live = located.as_ref().map(Project::workspace);
        let status = match live {
            None => WorkspaceStatus::Unavailable,
            Some(path) if Some(path) != started.as_deref() => WorkspaceStatus::Moved,
            Some(_) => WorkspaceStatus::Available,
        };
        let Some(path) = live.or(started.as_deref()) else {
            return Self {
                directory: "Unknown directory".into(),
                checkout: "Unknown checkout".into(),
                status,
            };
        };
        let checkout = origin.map_or_else(
            || {
                path.file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy()
                    .into_owned()
            },
            |saved| saved.checkout_label(path),
        );
        Self {
            directory: path.to_string_lossy().into_owned(),
            checkout,
            status,
        }
    }
}

/// One native lookup per distinct origin, regardless of the number of
/// conversations saved in that checkout. Never follow a stored absolute path.
pub(super) async fn describe(
    memory: MemoryStore,
    project: Project,
    catalog: Vec<SessionCatalogRecord>,
) -> Result<Vec<(SessionCatalogRecord, SessionWorkspace)>> {
    Ok(tokio::task::spawn_blocking(move || {
        let mut cache = HashMap::new();
        catalog
            .into_iter()
            .map(|row| {
                let workspace = cache
                    .entry(row.workspace_origin.clone())
                    .or_insert_with(|| SessionWorkspace::resolve(&memory, &project, &row));
                (row, workspace.clone())
            })
            .collect()
    })
    .await?)
}
