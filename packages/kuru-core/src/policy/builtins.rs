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
        Mode::Polyvagal => polyvagal,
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

fn polyvagal(profile: &mut ModeDeclaration, ids: &BTreeMap<&str, &str>) {
    let coordinate = ids["Connection"];
    let act = ids["Mobilization"];
    let pause = ids["Conservation"];
    profile.claims.insert("roles.seeds".into(), Claim {
        sources: vec![
            "https://pmc.ncbi.nlm.nih.gov/articles/PMC9216697/".into(),
            "https://pmc.ncbi.nlm.nih.gov/articles/PMC12937499/".into(),
        ],
        disputed_because: Some("The physiological and evolutionary account of these three responses is disputed. They are metaphors for work. Kuru has no physiological signal and cannot infer a nervous system state from writing.".into()),
        departure: Some(Departure {
            rule: "runtime.equal_peers".into(),
            reason: "The tendencies overlap. An explicit request or checked result can change the next speaker in either direction. No fixed ladder or standing leader governs the response.".into(),
        }),
    });
    set(
        profile,
        "roles.registers",
        json!({
            (coordinate): "Use warm, concrete language. Ask who needs to know what changed. Before coordinating a decision, distinguish a successful check from proof that the whole task is safe. Prefer evidence from similar work in your authorized notes. Never infer a person's physiology.",
            (act): "Lead with one terse, reversible step. Check the actual blocker and name the result that would let work resume. Keep a private note of the attempted step, its source and what changed when checked. Never infer a person's physiology.",
            (pause): "Offer a low-demand option. Name one optional step that can wait and preserve every required permission and verification. Recall what helped on a similar task when the evidence is available. Keep the checked result with its source. Never infer a person's physiology."
        }),
    );
    set(
        profile,
        "flow.participation",
        json!({
            "shape":{"shortlist":{"k":2,"scope":"initial","returns":{"after":1},"joins":"all"}}
        }),
    );
    set(
        profile,
        "flow.opening",
        json!({
            "direct_address": true,
            "first": [coordinate, act],
            "cues": [
                {"phrases":["list the current directory","list this directory","list files"],
                    "invite":[act], "direct":true},
                {"phrases":["slow down","keep it simple","one step at a time","simplify","take a break"],
                    "invite":[pause,coordinate], "weights":{(act):50}},
                {"phrases":["blocked","blocker","failed","failure","stuck","roll back","rollback"],
                    "invite":[act,pause], "weights":{(coordinate):50}},
                {"phrases":["more detail","more details","explain further","walk me through"],
                    "invite":[coordinate,act], "weights":{(pause):50}},
                {"observed":"blocked","invite":[pause],"weights":{(coordinate):50,(act):50}},
                {"observed":"checked","invite":[coordinate]}
            ]
        }),
    );
    set(
        profile,
        "peering.relationships",
        json!({
            "protection": {
                "instruction":"Preserve the last working checkpoint. Ask which risk or effort this avoids.",
                "public_voice":"members_only"
            },
            "polarization": {
                "instruction":"Keep the case for acting and the case for pausing distinct. Ask what observation would change either one.",
                "public_voice":"members_only"
            },
            "alliance": {
                "instruction":"Name a next step and how to coordinate it. Use only the wording each member offered this turn.",
                "public_voice":"joint"
            }
        }),
    );
}
