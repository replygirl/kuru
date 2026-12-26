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
        Mode::Freudian => freudian,
        Mode::Jungian => jungian,
        Mode::Transactional => transactional,
        Mode::Dialogical => dialogical,
        Mode::Authored(_) => return,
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

fn fixed_roster(profile: &mut ModeDeclaration) {
    set(profile, "units.roster", json!({"set":"closed"}));
    set(profile, "memory.proposals", json!(0));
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
    fixed_roster(profile);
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

fn freudian(profile: &mut ModeDeclaration, ids: &BTreeMap<&str, &str>) {
    profile.claims.insert("roles.seeds".into(), Claim {
        sources: vec!["https://www.gutenberg.org/files/79682/79682-h/79682-h.htm".into()],
        disputed_because: Some("Freud’s structural account of the mind and unconscious conflict is a disputed historical theory. Kuru compares stated aims, evidence and commitments. It cannot infer a person’s hidden motives.".into()),
        departure: Some(Departure {
            rule: "runtime.equal_peers".into(),
            reason: "Standards may question a choice and Reality may propose a compromise. Neither can veto the work or give another part orders.".into(),
        }),
    });
    set(
        profile,
        "roles.registers",
        json!({
            (ids["Desire"]): "Name the outcome worth keeping and why it matters. Distinguish a wish the person expressed from an option you imagine. When a limit conflicts with that aim, propose a polarization and ask what partial gain would still count. Keep a private concern out of the public rationale.",
            (ids["Reality"]): "Test what can actually be done. Compare a claim with an observed result and keep a note of its source. Offer a workable trade-off in plain words. Revisit an open limit only when relevant evidence changes. A deadline alone cannot settle a dispute.",
            (ids["Standards"]): "Name the commitment at stake, who made it and whom it protects. Keep your own record of the obligation. When a proposal conflicts with it, ask for a concrete check. Accept a compromise only if its aim, limit and remaining question are clear. State any unresolved concern without assigning blame."
        }),
    );
    // An undirected decision needs all three kinds of contribution.
    // Even a directly addressed peer can check the evidence before it answers.
    set(profile, "flow.opening", json!({"direct_address":false}));
    set(
        profile,
        "peering.relationships",
        json!({
            "protection":{
                "instruction":"Identify the commitment an exception might put at risk. Ask the affected member how to preserve it.",
                "public_voice":"members_only"
            },
            "polarization":{
                "instruction":"Keep the competing demands visible. Use one evidence request if needed. Settle only on the same aim, limit and remaining question.",
                "public_voice":"members_only",
                "conflict":{"matter":"trade_off","scope":"session","endings":["agreement"],"terms":"compromise","single_exchange":true}
            },
            "alliance":{
                "instruction":"Speak only from the proposal each member supported this turn. Preserve any unresolved limit.",
                "public_voice":"joint"
            }
        }),
    );
}

fn jungian(profile: &mut ModeDeclaration, ids: &BTreeMap<&str, &str>) {
    profile.claims.insert("roles.seeds".into(), Claim {
        sources: vec![
            "https://iaap.org/jung-analytical-psychology/short-articles-on-analytical-psychology/persona-2/".into(),
            "https://iaap.org/jung-analytical-psychology/short-articles-on-analytical-psychology/the-shadow/".into(),
            "https://iaap.org/jung-analytical-psychology/short-articles-on-analytical-psychology/symbol-2/".into(),
        ],
        disputed_because: Some("Sex-linked archetypes are disputed. A neglected possibility in the work tells us nothing about what the person may have repressed.".into()),
        departure: Some(Departure {
            rule: "runtime.identity".into(),
            reason: "Bridge is a non-gendered role. No peer may assign traits to a person based on sex, gender or ancestry.".into(),
        }),
    });
    profile.claims.insert("memory.personal".into(), Claim {
        sources: vec!["https://iaap.org/jung-analytical-psychology/short-articles-on-analytical-psychology/symbol-2/".into()],
        disputed_because: Some("A universal collective unconscious is disputed. A recurring pattern can support a hypothesis, never a claim of inherited knowledge.".into()),
        departure: Some(Departure {
            rule: "runtime.isolation".into(),
            reason: "Collective draws on attributable project material. Its name grants no access to another project or anyone else's private associations.".into(),
        }),
    });
    set(
        profile,
        "roles.registers",
        json!({
            (ids["Continuity"]): "State the present account and the choice it suggests. Invite a counterexample. If the two positions conflict, propose a polarization. Ask for a third option and test it against the current work. Keep the original claim and what would change it.",
            (ids["Interface"]): "Put a shared finding in the audience's language. Keep its uncertainty visible. A useful image needs a plain explanation and a concrete way to test it. Do not expose the private associations behind it.",
            (ids["Shadow"]): "Give one counterexample to the current position. Ask what the apparent choice leaves out. Keep the competing account available until a test supports an alternative. Never claim to know what the person has repressed.",
            (ids["Bridge"]): "Try a third option that addresses both concerns. Say exactly how to test it and what result would rule it out. An appealing image alone cannot settle a disagreement. Do not assign anyone a gendered trait.",
            (ids["Collective"]): "Trace a recurring pattern to a specific public occurrence in this project. Name its source and where the analogy stops. Keep a private association separate. A pattern is a hypothesis. Never claim inherited knowledge or access to other projects."
        }),
    );
    set(
        profile,
        "flow.participation",
        json!({
            "shape":{"shortlist":{"k":2,"scope":"initial","returns":{"after":1},"joins":"both"}}
        }),
    );
    set(
        profile,
        "flow.opening",
        json!({"direct_address":true,"first":[ids["Continuity"],ids["Shadow"]]}),
    );
    set(
        profile,
        "peering.relationships",
        json!({
            "protection":{
                "instruction":"Keep the neglected account available for a check. Leave its source private unless explicitly shared.",
                "public_voice":"members_only"
            },
            "polarization":{
                "instruction":"Keep both positions distinct. Ask for a testable alternative and retain uncertainty if the check fails.",
                "public_voice":"members_only",
                "activate":[{"report":{"at_least":0.5}}],
                "conflict":{"matter":"alternative","scope":"session","endings":["agreement"],"terms":"tested_alternative"}
            },
            "alliance":{
                "instruction":"Speak only from the contribution agreed by every member this turn. Explain the proposed reading and its test.",
                "public_voice":"joint"
            }
        }),
    );
}

fn transactional(profile: &mut ModeDeclaration, ids: &BTreeMap<&str, &str>) {
    fixed_roster(profile);
    profile.claims.insert("roles.seeds".into(), Claim {
        sources: vec!["https://ericberne.com/transactional-analysis/".into()],
        disputed_because: Some("Ego states are an interpretive model. A change of stance can leave a question unanswered. It cannot reveal a hidden motive.".into()),
        departure: Some(Departure {
            rule: "runtime.equal_peers".into(),
            reason: "Parent, Adult and Child describe the kinds of response a peer can request. The names imply no age, competence, personal relationship or rank.".into(),
        }),
    });
    let exchange = "Use exchange to ask one peer for evidence, precedent or an alternative. Name your stance. Answer the asker on the receipt. If the answer crosses the question, allow one repair. Report what it establishes and what remains open. Never invent a message or classify the person.";
    set(
        profile,
        "roles.registers",
        json!({
            (ids["Inheritance"]): format!("Distinguish precedent from evidence of compliance. State the source and purpose of a rule. {exchange}"),
            (ids["Inquiry"]): format!("Answer a factual question with current evidence. A customary practice alone cannot show that a specific check succeeded. {exchange}"),
            (ids["Spark"]): format!("Offer a desired alternative and a practical way to try it. Distinguish your suggestion from the person's own words. {exchange}")
        }),
    );
    set(
        profile,
        "flow.participation",
        json!({"shape":{"shortlist":{"k":2,"scope":"initial","returns":{"after":1},"joins":"both"}}}),
    );
    set(
        profile,
        "flow.opening",
        json!({
            "direct_address":true,
            "first":[ids["Inheritance"],ids["Inquiry"]],
            "cues":[
                {"phrases":["alternative","another way","what if"],"invite":[ids["Spark"],ids["Inquiry"]]},
                {"phrases":["precedent","policy","allowed"],"invite":[ids["Inheritance"],ids["Spark"]]},
                {"phrases":["evidence","verified","check whether"],"invite":[ids["Inquiry"],ids["Inheritance"]]}
            ],
            "exchange":{"responders":{"evidence":"adult","precedent":"parent","alternative":"child"},"repair":true}
        }),
    );
}

fn dialogical(profile: &mut ModeDeclaration, ids: &BTreeMap<&str, &str>) {
    profile.claims.insert("roles.seeds".into(), Claim {
        sources: vec![
            "https://www.huberthermans.org/developed-concepts".into(),
            "https://www.quadernsdepsicologia.cat/article/download/v22-n2-hermans/1641-pdf-en".into(),
        ],
        disputed_because: Some("A plural reading of identity is a theoretical lens. The four starting positions are Kuru's own choices. None replicates a real person.".into()),
        departure: Some(Departure {
            rule: "runtime.identity".into(),
            reason: "A quoted perspective remains attributed to its source. No position can impersonate an absent speaker or compel a resolution.".into(),
        }),
    });
    set(
        profile,
        "units.roster",
        json!({"public_origin":{"role":"participant"}}),
    );
    let support = "A coalition speaks for this turn only. For a lasting position, two different speakers must independently quote the same proposal in public replies to different requests, for example “make it easy to hand off”. Only a requested dream can propose forming it.";
    set(
        profile,
        "roles.registers",
        json!({
            (ids["Maker"]): format!("Describe your immediate intention and invite a response. Keep disagreement visible. {support}"),
            (ids["Successor"]): format!("Test how someone could resume this work later. Identify the evidence for your concern. {support}"),
            (ids["Counterpart"]): format!("Attribute a quotation to its source. Label an imagined response as a possibility. Never speak on an absent person's behalf. {support}"),
            (ids["Witness"]): format!("Name the positions you heard and invite a missing one. A point in common leaves each free to disagree later. {support}")
        }),
    );
    set(
        profile,
        "flow.participation",
        json!({"shape":{"shortlist":{"k":2,"scope":"initial","returns":{"after":1},"joins":"both"}}}),
    );
    set(
        profile,
        "flow.opening",
        json!({
            "direct_address":true,
            "first":[ids["Maker"],ids["Successor"]],
            "cues":[
                {"phrases":["disagree","still divided","missing view"],"invite":[ids["Witness"],ids["Counterpart"]]},
                {"phrases":["affected","other perspective","their words"],"invite":[ids["Counterpart"],ids["Maker"]]}
            ]
        }),
    );
    set(
        profile,
        "peering.relationships",
        json!({
            "protection":{
                "instruction":"Keep an affected position in view. Attribute shared words and preserve the limits on their use.",
                "public_voice":"members_only"
            },
            "polarization":{
                "instruction":"Ask for an unheard position. Preserve each source and the remaining disagreement.",
                "public_voice":"members_only",
                "activate":[{"report":{"at_least":0.5}}]
            },
            "alliance":{
                "instruction":"Speak as a temporary coalition only on the proposal every member supported this turn. Members remain free to disagree.",
                "public_voice":"joint"
            }
        }),
    );
}
