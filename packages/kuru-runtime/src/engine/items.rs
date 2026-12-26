//! Keep the decision trace outside the actor's prompt. The memory facade
//! checks the outer source before selecting any item or revealing a reference.
use super::*;
use kuru_memory::{ActorMemory, HistoryWindow};

impl Harness {
    pub(super) async fn tool_memory(&self, sender: &str, speaking: bool) -> Result<ActorMemory> {
        let access = if let Some(grant) = self.tool_batches.grant(sender)? {
            self.memory.for_actor(grant)?
        } else {
            self.actor_memory(
                &self.memory,
                sender,
                if speaking {
                    ActorPhase::Speak
                } else {
                    ActorPhase::Deliberate
                },
            )
            .await?
        };
        access.authored(&self.tool_writer(sender)?)
    }

    pub(super) async fn recalled_items(
        &self,
        memory: &ActorMemory,
        phase: ActorPhase,
    ) -> Result<Option<Box<HistoryWindow>>> {
        let grant = memory.grant();
        if phase == ActorPhase::Compact || !grant.notes() || grant.items().is_none() {
            return Ok(None);
        }
        let items = memory
            .item_notes(16)
            .await
            .map_err(crate::actor::MemoryFailure)?;
        let actor = grant.request().actor;
        for notice in items.decisions {
            // A single effective rule is enough evidence even if many
            // notes or repeated tool continuations depend on it.
            if phase == ActorPhase::Dream
                || self.first_notice(actor, "item", &serde_json::to_string(&notice)?)
            {
                self.emit_event(Event::Item {
                    actor: actor.into(),
                    notice,
                });
            }
        }
        Ok(Some(Box::new(HistoryWindow {
            messages: items.rows.into_iter().map(|row| row.message).collect(),
            total_rows: items.total_rows,
        })))
    }
}

pub(super) fn offer_kinds(access: &ActorMemory, tools: &mut [ToolSpec]) {
    let grant = access.grant();
    if grant.notes()
        && let Some(items) = grant.items()
        && items.kinds().next().is_some()
        && let Some(tool) = tools.iter_mut().find(|t| t.name == "remember")
    {
        tool.description
            .push_str(" To classify a private note, provide item and text alone.");
        tool.parameters["properties"]["item"] =
            json!({"type":"string","enum":items.kinds().collect::<Vec<_>>()});
    }
}

pub(super) fn selected_kind<'a>(
    access: &ActorMemory,
    call: &'a ToolCall,
) -> Result<Option<&'a str>> {
    if call.arguments.get("item").is_none() {
        return Ok(None);
    }
    let kind = string_arg(&call.arguments, "item")?;
    let grant = access.grant();
    ensure!(
        call.arguments
            .as_object()
            .is_some_and(|args| args.len() == 2)
            && grant.notes()
            && grant.items().is_some_and(|s| s.kinds().any(|k| k == kind)),
        "memory.items requires an authorized private kind and text only"
    );
    Ok(Some(kind))
}
