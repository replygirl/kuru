//! Only explicitly public fields may cross a client transport.
use crate::Event;
use kuru_connectors::project_text;
use serde_json::{Value, json};

pub const TEXT_LIMIT: usize = 32 * 1024;

pub fn public_text(input: &str, limit: usize) -> (String, bool) {
    let projected = project_text(input).unwrap_or_else(|_| "[unavailable]".into());
    let mut text = String::new();
    let mut truncated = false;
    for ch in projected
        .chars()
        .filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\t'))
    {
        if text.len() + ch.len_utf8() > limit {
            truncated = true;
            break;
        }
        text.push(ch);
    }
    (text, truncated)
}

/// Modes may use private, human-readable keys instead of the shipped UUIDs.
pub fn public_actor(actor: &str) -> uuid::Uuid {
    uuid::Uuid::parse_str(actor).unwrap_or_else(|_| {
        uuid::Uuid::new_v5(
            &uuid::Uuid::NAMESPACE_URL,
            format!("kuru.headless-speaker.v1\0{actor}").as_bytes(),
        )
    })
}

pub fn public_interaction(actor: &str, notice: &crate::InteractionNotice) -> Value {
    use crate::InteractionNotice;
    let actor = public_actor(actor);
    match notice {
        InteractionNotice::Worker {
            ordinal,
            state,
            requests,
        } => {
            json!({"phase":"worker","actor":actor,"worker":ordinal,"state":state,"requests":requests})
        }
        InteractionNotice::Member {
            member,
            direction,
            degree,
            ..
        } => {
            json!({"phase":"interaction","actor":actor,"member":public_actor(member),"direction":direction,"degree":degree})
        }
        InteractionNotice::Conflict {
            relationship,
            proposed,
            ended,
            ..
        } => {
            json!({"phase":"conflict","actor":actor,"relationship":public_actor(relationship),"proposed":proposed,"ended":ended})
        }
        InteractionNotice::Consent {
            holder,
            step,
            decision,
            consequence,
        } => {
            json!({"phase":"consent","actor":actor,"holder":public_actor(holder),"step":step,"decision":decision,"consequence":consequence})
        }
        InteractionNotice::Transfer {
            owner,
            recipient,
            status,
            ..
        } => {
            json!({"phase":"transfer","actor":actor,"source":public_actor(owner),"recipient":public_actor(recipient),"status":status})
        }
        InteractionNotice::Impression { apparent } => {
            json!({"phase":"impression","source":actor,"apparent":public_actor(apparent)})
        }
    }
}

/// A completed retry can have no live statuses. Both projections read
/// the same event and never consult the current mode or private reason.
pub fn public_selection(event: &Event) -> Option<Value> {
    let Event::SpeakerSelection {
        actor,
        evidence: Some(evidence),
        ..
    } = event
    else {
        return None;
    };
    if !evidence.valid() || actor.is_empty() {
        return None;
    }
    let speaker = public_actor(actor);
    let mut choice =
        json!({"speaker": speaker, "dynamic": evidence.dynamic, "rule": evidence.rule});
    if let Some(cause) = evidence.fallback {
        choice["fallback"] = json!(cause);
    }
    Some(choice)
}

pub fn tool_status(mut record: Value, mcp: Option<&kuru_core::McpToolIdentity>) -> Value {
    if let (Some(name), Some(identity)) = (record["name"].as_str(), mcp)
        && kuru_connectors::valid_mcp_identity(name, identity)
    {
        record["mcp"] = json!(identity);
    }
    record
}

// Never serialize a runtime event directly to an attached client.
pub fn public_status(event: &Event) -> Option<Value> {
    Some(match event {
        Event::ActorLifecycle { actor, notice } => {
            json!({"phase":"actor-lifecycle", "actor":public_text(actor,256).0,
            "action":notice.action, "reason":notice.reason, "replacements":notice.replacements,
            "limit":crate::ActorNotice::LIMIT})
        }
        // Item rules, signal values and declared cues stay in local inspection.
        Event::Item { actor, .. } => json!({"phase":"item","actor":public_actor(actor)}),
        Event::Condition { actor, notice } => {
            use crate::ConditionNotice;
            let change = match notice {
                ConditionNotice::Task { .. } => "task",
                ConditionNotice::Signal { .. } => "signal",
                ConditionNotice::Zone { .. } => "zone",
                ConditionNotice::Frame { .. } => "frame",
                ConditionNotice::Pace { .. } => "pace",
            };
            json!({"phase":"condition","actor":public_actor(actor),"change":change})
        }
        Event::Interaction { actor, notice } => public_interaction(actor, notice),
        Event::Arrangement { notice, .. } => {
            json!({"phase":"arrangement","notice":notice})
        }
        Event::UnitChanged {
            actor,
            cause,
            standing,
        } => {
            json!({"phase":"unit-changed","actor":public_actor(actor),"cause":public_text(cause,64).0,"standing":standing})
        }
        Event::UnitDegree { actor, degree } => {
            let (kind, level) = match degree {
                crate::UnitDegree::Unit { unit, level, .. } => (unit.label(), level),
                crate::UnitDegree::External { level } => ("external", level),
            };
            json!({"phase":"unit-degree","actor":public_actor(actor),"kind":kind,"level":level})
        }
        Event::Active { .. } => json!({"phase":"active"}),
        Event::Idle { .. } => json!({"phase":"idle"}),
        Event::SpeakerSelection { .. } => {
            json!({"phase":"selecting","selection":public_selection(event)})
        }
        Event::ToolStarted {
            call_id, name, mcp, ..
        } => tool_status(
            json!({"tool":"started",
                "call_id": public_text(call_id, 256).0, "name":public_text(name, 256).0}),
            mcp.as_ref(),
        ),
        Event::ToolSettled { observation, .. } => tool_status(
            json!({"tool":"settled",
                "call_id":public_text(&observation.call_id,256).0,
                "name":public_text(&observation.name,256).0, "outcome":observation.outcome}),
            observation.mcp.as_deref(),
        ),
        Event::Budget { reason, .. } => json!({"phase":"limited", "reason":reason}),
        Event::Response { .. } => json!({"phase":"response-ready"}),
        Event::Error { .. } => json!({"phase":"error"}),
        _ => return None,
    })
}
