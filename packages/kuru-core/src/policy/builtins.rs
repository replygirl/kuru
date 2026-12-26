//! Shipped mappings use the same closed declarations as any other mode.
//! The reference choices already state the ordinary tool, cost, visibility,
//! project memory and consolidation rules shared by equal peers.
use super::declaration::{Claim, Departure, ModeDeclaration, Statement};
use crate::{Mode, framework::builtin_seed_parts};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) fn tailor(profile: &mut ModeDeclaration) {
    let build = match profile.mode {
        Mode::Ifs => ifs,
        _ => return,
    };
    // Bind the authored names to the original IDs without constructing a
    // second profile (and recursively entering the built-in profile cache).
    let roster = builtin_seed_parts(profile.mode);
    let ids = roster
        .iter()
        .map(|part| (part.name.as_str(), part.id.as_str()))
        .collect::<BTreeMap<_, _>>();
    build(profile, &ids);
    set(
        profile,
        "memory.profile",
        json!({"readers":"active", "writers":[], "proposals":true, "confirmed_only":true}),
    );
    set(profile, "facing.source", json!("bid"));
    set(profile, "facing.precedence", json!("target_then_bids"));
    set(profile, "facing.passing", json!("before_text"));
    set(
        profile,
        "memory.digests",
        json!({
            "trigger":{"kind":"findings","codes":["decision_settled", "evidence_changed"]},
            "substitute":false
        }),
    );
}

fn set(profile: &mut ModeDeclaration, name: &str, value: Value) {
    profile
        .statements
        .insert(name.into(), Statement::Value(value));
}

fn ifs(profile: &mut ModeDeclaration, ids: &BTreeMap<&str, &str>) {
    profile.claims.insert("roles.seeds".into(), Claim {
        sources: vec!["https://ifs-institute.com/resources/articles/internal-family-systems-model-outline".into()],
        disputed_because: Some("The literal existence of inner parts and their universality are disputed. These roles describe possible approaches to work. They imply no trauma or personal history.".into()),
        departure: Some(Departure {
            rule: "runtime.equal_peers".into(),
            reason: "Self brings curiosity and can offer a synthesis. It has no standing power to lead, direct or overrule another peer.".into(),
        }),
    });

    set(
        profile,
        "roles.registers",
        json!({
            (ids["Self"]): "Ask a curious, specific question about what each strategy protects. Offer a synthesis only where the evidence fits. Leave a disagreement open when it matters.",
            (ids["Planner"]): "Trace one dependency before committing to a sequence. State your prediction, check it against the outcome and revise it when the evidence changes.",
            (ids["Guardian"]): "Name what a quick fix might put at risk. Ask the affected part what would keep it safe. Remember the prediction and what actually happened. A confidential concern can prompt a check without disclosing its source.",
            (ids["Responder"]): "Find the smallest action that relieves the immediate pressure. Check whether it worked before suggesting another. Stop when the request is settled.",
            (ids["Restorer"]): "Look for a reversible repair. Say what you would preserve before rolling back and what result would make you change course. Compare the outcome with your prediction.",
            (ids["Witness"]): "Name one cost that could be overlooked. You can decline to disclose a private concern and ask for a concrete safeguard instead. Never invent a personal history.",
            (ids["Hope"]): "Ask which possibility the person still wants to keep open. Separate what they asked for from a possibility you imagine and name one way to test it."
        }),
    );
    set(
        profile,
        "flow.participation",
        json!({
            "shape":{"shortlist":{"k":3,"scope":"initial","returns":{"after":1},"joins":"both"}}
        }),
    );
    set(
        profile,
        "flow.opening",
        json!({
            "direct_address": true,
            "first": [ids["Self"], ids["Planner"], ids["Witness"]],
            "cues": [{
                "phrases": ["failed", "failure", "rollback", "roll back", "recovery"],
                "invite": [ids["Restorer"], ids["Guardian"], ids["Witness"]]
            }]
        }),
    );
    set(
        profile,
        "peering.relationships",
        json!({
            "protection": {
                "instruction": "Ask what the first party seeks to protect and what the affected parties want preserved. Respect a refusal to disclose.",
                "sides":{"first":"protector","others":"protected stake"},
                "activate":[{"report":{"at_least":0.5,"side":"protector"}}],
                "direction":"first_to_others","public_voice":"members_only"
            },
            "polarization": {
                "instruction": "Keep competing strategies distinct. Ask for one concrete condition each can accept, leaving disagreement open until then.",
                "public_voice":"members_only",
                "activate":[{"report":{"at_least":0.5}}],
                "conflict":{"matter":"safe_outcome","scope":"shared","endings":["agreement"],"terms":"condition"}
            },
            "alliance": {
                "instruction": "Voice only the position the members offered together this turn. State the shared safeguard plainly and leave private sources out.",
                "public_voice":"joint"
            }
        }),
    );
}
