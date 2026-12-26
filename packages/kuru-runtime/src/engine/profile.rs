//! A checked profile action is always private. The owner takes the actor
//! and source turn from the same writer binding as other personal writes.
use super::*;
use kuru_core::ProfileAccess;
use kuru_memory::{ProfileKind, ProfileValue};

pub(super) fn offer(tools: &mut Vec<ToolSpec>, access: ProfileAccess) {
    if !(access.write || access.suggest) || !tools.iter().any(|tool| tool.name == "remember") {
        return;
    }
    let mut properties = json!({
        "scope": {"type":"string", "enum":["personal"]},
        "kind": {"type":"string", "enum":["fact","preference","request"]},
        "text": {"type":"string","minLength":1,"maxLength":4096}
    });
    let mut description = if access.write {
        "Add a statement the person made to the personal profile across enabled projects."
            .to_owned()
    } else {
        "Suggest a personal profile entry from this turn. It stays private until the person confirms it.".to_owned()
    };
    description.push_str(" Use only stated facts, preferences or standing requests. Keep interpretations in private notes.");
    if access.suggest {
        description.push_str(" For a correction, copy the existing entry's reference into corrects. Corrections always require human confirmation.");
        properties["corrects"] = json!({"type":"string"});
    }
    tools.push(spec(
        "remember_profile",
        &description,
        properties,
        &["scope", "kind", "text"],
    ));
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Arguments {
    scope: String,
    kind: ProfileKind,
    text: String,
    corrects: Option<String>,
}

impl Harness {
    pub(super) async fn remember_profile(
        &self,
        sender: &str,
        call: &ToolCall,
        speaking: bool,
        cancellation: &CancellationToken,
    ) -> Result<String> {
        let args: Arguments = serde_json::from_value(call.arguments.clone())
            .map_err(|_| anyhow::anyhow!("invalid personal profile arguments"))?;
        ensure!(
            args.scope == "personal",
            "the profile requires explicit personal scope"
        );
        let value = ProfileValue {
            kind: args.kind,
            text: args.text,
        };
        value.validate()?;
        let actor = self.tool_memory(sender, speaking).await?;
        let grant = actor.grant();
        let access = grant.profile();
        let direct = access.write && args.corrects.is_none();
        ensure!(direct || access.suggest, "profile contribution denied");
        let active = self
            .personal_for(grant, &self.topology)
            .context("personal profile unavailable for this actor")?;
        active.check_recipient(self.provider.as_ref()).await?;
        active.access.check().await?;
        cancellation.check()?;
        self.tool_batches
            .serial_effect(sender)?
            .store(true, Ordering::Release);
        if let Err(error) =
            Box::pin(actor.remember_profile(&active.access, value, args.corrects)).await
        {
            match active.access.reconcile_append().await {
                Ok(Some(true)) => {}
                Ok(Some(false) | None) => return Err(error),
                Err(_) => return Err(error.context(ToolStop::Unknown)),
            }
        }
        Ok(if direct {
            "added to the personal profile"
        } else {
            "suggested for human review, the current profile is unchanged"
        }
        .into())
    }
}
