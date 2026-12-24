//! Create one deliberate transfer on the same checked path as a mode.
//! The app opens its ordinary built-in profile to inspect and forget it.
use anyhow::Result;
use kuru_core::{
    ActorPhase, Mode, ModeProfile,
    declaration::{ModeDeclaration, Statement},
    visibility::Request,
};
use kuru_memory::{MemoryStore, SessionDriverTarget};
use serde_json::json;
use std::path::Path;

pub async fn seed(store: &MemoryStore, scope: &str, project: &Path) -> Result<(String, i64, i64)> {
    let mode = Mode::Ifs;
    let peers = ModeProfile::builtin(mode).roles.seeds();
    let mut declaration = ModeDeclaration::empty(mode);
    for (key, value) in [
        (
            "condition.frames",
            json!({"initial":"wait","choices":{"wait":"Think.","open":"Speak."},"revisable":true,"disclosed":false}),
        ),
        (
            "peering.holds",
            json!([{"name":"reply","sender":peers[0].id,"recipient":peers[1].id,"until":{"kind":"frame","name":"open"}}]),
        ),
    ] {
        declaration
            .statements
            .insert(key.into(), Statement::Value(value));
    }
    let profile = declaration.resolve(16)?;
    let (writer, driver) = store.bind_project_driver(project).await?;
    driver
        .select(SessionDriverTarget::Absent("held-seed".into()))
        .await?;
    writer
        .put(
            &profile.memory.state_keys(scope, mode).membership,
            &json!({"record_format":"membership.v1","parts":peers,"relationships":[]}),
        )
        .await?;
    let actor = |id: &str| {
        writer.for_actor(
            profile
                .grant_in(
                    Request {
                        scope,
                        session: "held-seed",
                        actor: id,
                        phase: ActorPhase::Speak,
                        completed_turns: 0,
                        view: "main",
                    },
                    &Default::default(),
                    kuru_core::items::State {
                        frame: Some("wait".into()),
                        ..Default::default()
                    },
                )?
                .into(),
        )
    };
    actor(&peers[0].id)?
        .hold_mail(&actor(&peers[1].id)?, "WAITING-WORDING")
        .await?;
    let result = crate::digest::seed(&writer, scope, "held-seed").await;
    driver.close().await?;
    result
}
