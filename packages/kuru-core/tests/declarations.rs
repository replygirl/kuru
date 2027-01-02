#![cfg(test)]
#![allow(
    clippy::unreachable,
    reason = "unexpected fixture variants must fail the test"
)]

use anyhow::Result;
use kuru_core::{
    ActivationSource, ActorPhase, ContextSource, Mode, ModeProfile, SilentChoice, SpeakerPassing,
    declaration::{Claim, Departure, ModeDeclaration, ModeNotice, RuleOrigin, Statement},
};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

fn fixture() -> ModeDeclaration {
    let mut declaration = ModeDeclaration::empty(Mode::default());
    declaration.statements = BTreeMap::from([
        ("peering.direct".into(), Statement::None),
        ("flow.contributions".into(), Statement::None),
        ("visibility.history".into(), Statement::Value(json!(false))),
        ("visibility.notes".into(), Statement::None),
        (
            "facing.passing".into(),
            Statement::Value(json!("after_report")),
        ),
        ("facing.fallback".into(), Statement::None),
        ("memory.proposals".into(), Statement::None),
    ]);
    declaration.claims.insert(
        "peering.direct".into(),
        Claim {
            sources: vec!["Fixture source".into()],
            disputed_because: Some("Unverified framework interpretation".into()),
            departure: Some(Departure {
                rule: "runtime.equal_peers".into(),
                reason: "The source designates one permanent manager.".into(),
            }),
        },
    );
    declaration
}

#[test]
fn omitted_supplied_and_explicit_none_round_trip_with_independent_effects() -> Result<()> {
    let fixture = fixture();
    let mut ids = fixture.resolve(32)?.roles.authored_order();
    ids.reverse();
    let mut authored = fixture;
    authored
        .statements
        .insert("roles.order".into(), Statement::Value(json!(ids)));
    let encoded = serde_json::to_vec(&authored)?;
    let decoded: ModeDeclaration = serde_json::from_slice(&encoded)?;
    assert_eq!(decoded, authored);
    let profile = decoded.resolve(32)?;
    let check = authored.resolve(32)?;
    assert_eq!(profile.inspection, check.inspection);
    let record = &profile.inspection;
    assert_eq!(
        record.declaration.statements["peering.direct"],
        Statement::None
    );
    assert_eq!(
        record.declaration.statements["visibility.history"],
        Statement::Value(json!(false))
    );
    assert!(
        !record
            .declaration
            .statements
            .contains_key("visibility.transcript")
    );
    assert_eq!(
        record.defaults["visibility.transcript"].source,
        "public_transcript"
    );
    assert_eq!(record.defaults["facing.history"].choice, Statement::None);
    assert_eq!(record.defaults["roles.required"].source, "seed_roles");
    assert!(!record.defaults.contains_key("roles.order"));
    assert_eq!(profile.roles.authored_order(), ids);
    let active: BTreeSet<_> = ids.iter().cloned().collect();
    assert!(!profile.peering.allows_direct(&ids[0], &ids[1], &active));
    let drafts = BTreeMap::from([(ids[0].clone(), "draft".into())]);
    assert!(
        profile
            .flow
            .shared_contributions(&ids[0], None, &drafts)
            .is_empty()
    );
    assert_eq!(profile.activation.source, ActivationSource::Report);
    assert_eq!(profile.activation.passing, SpeakerPassing::AfterReport);
    assert_eq!(profile.activation.fallback, SilentChoice::StableId);
    assert_eq!(
        profile
            .visibility
            .context_sources(&ids[0], ActorPhase::Speak),
        [
            ContextSource::PublicTranscript,
            ContextSource::ExplicitInput
        ]
    );
    let plan = profile.memory.consolidation_plan(&ids);
    assert_eq!(plan.max_proposals_per_part, 0);
    assert!(plan.prompt.contains("No membership suggestions"));
    let mut notice = record.notice().unwrap();
    assert!(notice.valid());
    assert_eq!(notice.departures["peering.direct"], "runtime.equal_peers");
    notice
        .defaults
        .insert("roles.order".into(), "untrusted claim".into());
    assert!(!notice.valid());
    Ok(())
}

#[test]
fn model_statements_are_optional_closed_and_bound_to_identity() -> Result<()> {
    let mut declared = ModeDeclaration::empty(Mode::Freudian);
    let profile = declared.resolve(32)?;
    let id = profile.roles.seeds()[0].id.clone();
    let key = "models.codex_parts";
    assert!(profile.codex_parts.is_empty());
    assert_eq!(profile.inspection.defaults[key].choice, Statement::None);
    assert_eq!(
        ModeDeclaration::builtin(Mode::Freudian).statements[key],
        Statement::None
    );
    let mut select = |pair| {
        declared
            .statements
            .insert(key.into(), Statement::Value(json!({(&id):pair})));
        declared.resolve(32)
    };
    let chosen = select(json!({"model":"future","effort":"extensive"}))?;
    assert_eq!(chosen.codex_parts[&id].effort.as_deref(), Some("extensive"));
    assert_eq!(
        select(json!({"model":"other"}))?.codex_parts[&id].effort,
        None
    );
    for bad in [
        json!({"model":"bad","provider":"responses"}),
        json!({"model":""}),
        json!(["bad", "effort"]),
    ] {
        let refusals = select(bad).err().expect("invalid model declaration");
        assert_eq!(refusals.0[0].statement, key);
    }
    declared.statements.insert(key.into(), Statement::None);
    declared.claims.insert(
        key.into(),
        Claim {
            sources: vec!["Mode notes".into()],
            disputed_because: None,
            departure: Some(Departure {
                rule: "runtime.model_selection".into(),
                reason: "Use the project selection when an actor cannot have its own provider."
                    .into(),
            }),
        },
    );
    let notice = declared.resolve(32)?.inspection.notice().unwrap();
    assert_eq!(notice.departures[key], "runtime.model_selection");
    assert!(notice.valid());
    Ok(())
}

#[test]
fn journal_departures_require_the_rule_for_that_statement() -> Result<()> {
    // A valid rule from a different axis is still an invalid journal entry.
    // Include choices that can name more than one runtime restriction.
    let mut departures = BTreeMap::new();
    for (rule, choices) in [
        ("role_coverage", "roles.required"),
        ("unit_kind", "units.kinds"),
        ("public_drivers", "expression.observer"),
        ("restriction", "condition.level"),
        ("condition", "condition.frames"),
        ("membership", "units.roster memory.development"),
        (
            "equal_peers",
            "units.inside work.workspace peering.relationships",
        ),
        ("order", "roles.order layout.order"),
        ("reach", "layout.links"),
        ("current_signal", "layout.outside facing.history"),
        ("proposal_limit", "memory.proposals"),
        ("experience", "memory.experience"),
        (
            "truthful_record",
            "memory.items flow.contributions work.apparent_origin",
        ),
        ("speaker_eligibility", "facing.eligible attention.order"),
        ("exercise_bounds", "attention.procedure"),
        ("participation", "flow.opening"),
        ("register", "roles.registers"),
        ("isolation", "flow.contributors visibility.notes"),
        ("handoff_weights", "work.handoffs"),
        ("worker_limits", "work.workers"),
        ("consolidation", "memory.digests"),
    ] {
        for key in choices.split_whitespace() {
            departures.insert(key.to_owned(), format!("runtime.{rule}"));
        }
    }
    let notice = ModeNotice {
        defaults: BTreeMap::new(),
        departures,
    };
    let replayed: ModeNotice = serde_json::from_slice(&serde_json::to_vec(&notice)?)?;
    assert!(replayed.valid());
    for key in replayed.departures.keys() {
        let mut forged = replayed.clone();
        forged
            .departures
            .insert(key.clone(), "runtime.model_selection".into());
        assert!(!forged.valid(), "{key}");
    }
    let mut conflicting = replayed;
    let implicit = ModeDeclaration::empty(Mode::default()).resolve(32)?;
    conflicting.defaults.insert(
        "work.workers".into(),
        implicit.inspection.defaults["work.workers"].source.clone(),
    );
    assert!(!conflicting.valid());
    Ok(())
}

#[test]
fn imported_statements_report_independent_authority_violations() -> Result<()> {
    let mut mode = ModeDeclaration::empty(Mode::default());
    let attempts = [
        ("memory.join_histories", json!(true), "runtime.isolation"),
        (
            "units.roster",
            json!({"events":{"loss":[{"action":"join_histories"}]}}),
            "runtime.isolation",
        ),
        (
            "flow.opening",
            json!({"cues":[["speaker"]]}),
            "runtime.participation",
        ),
        (
            "work.workers",
            json!({"depth":0, "fan_out":4}),
            "runtime.worker_limits",
        ),
        (
            "condition.level",
            json!({"zones":[{"grant":"shell"}]}),
            "runtime.restriction",
        ),
        (
            "expression.influences",
            json!({"voice":{"visible_to_user":false}}),
            "runtime.public_drivers",
        ),
        (
            "peering.relationships",
            json!({"friend":{"supervisor":true}}),
            "runtime.equal_peers",
        ),
        (
            "memory.items",
            json!([{"rules":[{"when":{"read":true}}]}]),
            "runtime.isolation",
        ),
        (
            "memory.ties",
            json!([{"disguise":true}]),
            "runtime.truthful_record",
        ),
    ];
    for (key, value, _) in &attempts {
        mode.statements
            .insert((*key).into(), Statement::Value(value.clone()));
    }
    let imported: ModeDeclaration = serde_json::from_slice(&serde_json::to_vec(&mode)?)?;
    let refusals = imported.resolve(32).err().unwrap();
    for (key, _, rule) in attempts {
        assert!(
            refusals.0.iter().any(|fault| fault.statement == key
                && fault.rule == rule
                && fault.origin == RuleOrigin::Runtime),
            "{key}: {refusals}"
        );
    }
    Ok(())
}

#[test]
fn all_six_axes_report_path_rule_and_origin_before_activation() {
    let mut invalid = ModeDeclaration::empty(Mode::default());
    for (key, value) in [
        ("roles.order", json!([])),
        ("roles.required", json!(["missing"])),
        ("peering.direct", json!("only_one_supervisor")),
        ("flow.contributions", json!(["another_history"])),
        ("facing.source", json!({"report_or_draft":2.0})),
        ("facing.history", json!({"turns":0,"weight":1.0})),
        ("visibility.history", json!({"other":"secret"})),
        ("memory.proposals", json!(3)),
        ("flow.unimplemented", json!(true)),
    ] {
        invalid
            .statements
            .insert(key.into(), Statement::Value(value));
    }
    let faults = invalid.resolve(32).err().unwrap();
    assert_eq!(faults.0.len(), invalid.statements.len(), "{faults}");
    for (key, _) in invalid.statements {
        let fault = faults
            .0
            .iter()
            .find(|fault| fault.statement == key)
            .unwrap();
        assert!(!fault.reason.is_empty() && !fault.rule.is_empty());
        if key.starts_with("facing.") || key.starts_with("roles.") || key == "memory.proposals" {
            assert_eq!(fault.origin, RuleOrigin::Runtime);
        } else {
            assert_eq!(fault.origin, RuleOrigin::Declaration);
        }
    }
    let mut invalid = ModeDeclaration::builtin(Mode::default());
    let Statement::Value(seeds) = invalid.statements.get_mut("roles.seeds").unwrap() else {
        panic!()
    };
    seeds[0]["supervisor"] = json!(true);
    assert!(invalid.resolve(32).is_err());
}

#[test]
fn a_contested_replacement_requires_valid_evidence_and_preserves_the_rest() -> Result<()> {
    let mut declaration = fixture();
    let claim = Claim {
        sources: vec!["New source".into()],
        disputed_because: None,
        departure: None,
    };
    declaration
        .claims
        .insert("visibility.history".into(), claim.clone());
    let key = "peering.direct";
    let value = Statement::Value(json!(true));
    let replacement = declaration.replace_contested(key, value.clone(), claim.clone(), 32)?;
    let ids = replacement.roles.authored_order();
    assert!(
        replacement
            .peering
            .allows_direct(&ids[0], &ids[1], &ids.iter().cloned().collect())
    );
    assert!(
        declaration
            .replace_contested("visibility.history", value.clone(), claim.clone(), 32)
            .is_err()
    );
    assert!(
        declaration
            .replace_contested(key, Statement::Value(json!("unknown")), claim.clone(), 32)
            .is_err()
    );
    assert!(
        declaration
            .replace_contested(
                key,
                value.clone(),
                Claim {
                    sources: vec![],
                    ..claim.clone()
                },
                32
            )
            .is_err()
    );
    assert_eq!(declaration.statements[key], Statement::None);
    declaration.statements.insert(key.into(), value);
    declaration.claims.insert(key.into(), claim);
    assert_eq!(replacement.inspection.declaration, declaration);
    declaration.claims.get_mut(key).unwrap().departure = Some(Departure {
        rule: "runtime.role_coverage".into(),
        reason: "unrelated".into(),
    });
    declaration
        .claims
        .insert("unknown".into(), declaration.claims[key].clone());
    assert!(declaration.resolve(32).err().unwrap().0.len() >= 2);
    Ok(())
}

#[test]
fn all_builtins_are_fully_stated_and_keep_their_effects() -> Result<()> {
    for mode in Mode::ALL {
        let profile = ModeProfile::builtin(mode);
        let declaration = ModeDeclaration::builtin(mode);
        let roundtrip: ModeDeclaration =
            serde_json::from_str(&serde_json::to_string(&declaration)?)?;
        let resolved = roundtrip.resolve(32)?;
        assert_eq!(profile.roles.seeds(), resolved.roles.seeds());
        assert_eq!(profile.activation, resolved.activation);
        assert_eq!(profile.inspection, resolved.inspection);
        assert!(profile.inspection.defaults.is_empty());
        let notice = profile.inspection.notice();
        assert_eq!(
            notice.is_some(),
            declaration.claims.values().any(|c| c.departure.is_some())
        );
        assert!(notice.is_none_or(|notice| notice.valid()));
        assert!(declaration.resolve(0).is_err());
    }
    Ok(())
}

#[test]
fn scoped_choices_keep_their_effects_and_report_independent_faults() -> Result<()> {
    let mut source = ModeDeclaration::empty(Mode::Ifs);
    let roster = ModeProfile::builtin(Mode::Ifs).roles.authored_order();
    let actor = &roster[0];
    for (key, value) in [
        (
            "memory.stores",
            json!([{"name":"shared","readers":[actor],"writers":[roster[1]]}]),
        ),
        (
            "visibility.withhold",
            json!([{"id":"defer","actor":actor,"source":{"kind":"read","store":"shared"},"until_turn":1}]),
        ),
        (
            "memory.consolidation",
            json!({"participants":[actor],"prompt":"Summarize your own work.","phase":"review","max_proposals_per_part":1}),
        ),
        (
            "memory.development",
            json!([{"name":"stage","subject":{"kind":"mode"},"steps":[{"when":{"kind":"completed-turns","minimum":2}}]}]),
        ),
    ] {
        source
            .statements
            .insert(key.into(), Statement::Value(value));
    }
    let bytes = serde_json::to_vec(&source)?;
    let profile = serde_json::from_slice::<ModeDeclaration>(&bytes)?.resolve(32)?;
    assert_eq!(profile.inspection.declaration, source);
    assert_eq!(profile.memory.declared_stores()[0].name, "shared");
    assert_eq!(profile.visibility.rules()[0].id, "defer");
    let plan = profile.memory.consolidation_plan(&roster);
    assert_eq!(plan.participants, std::slice::from_ref(actor));
    assert_eq!(plan.max_proposals_per_part, 1);
    assert_eq!(
        profile.inspection.defaults["memory.proposals"].choice,
        Statement::Value(json!(1))
    );
    assert_eq!(profile.memory.development()[0].name, "stage");

    let mut promoted = source.clone();
    promoted
        .statements
        .insert("memory.proposals".into(), Statement::Value(json!(1)));
    let Statement::Value(tracks) = promoted.statements.get_mut("memory.development").unwrap()
    else {
        unreachable!()
    };
    tracks[0]["steps"][0]["plan"] = json!(plan);
    tracks[0]["steps"][0]["plan"]["max_proposals_per_part"] = json!(2);
    let limit = promoted.resolve(32).err().unwrap();
    assert_eq!(limit.0[0].statement, "memory.development");

    source
        .statements
        .insert("memory.proposals".into(), Statement::None);
    let conflict = source.resolve(32).err().unwrap();
    assert_eq!(conflict.0[0].statement, "memory.proposals");
    source.statements.remove("memory.proposals");
    for (key, value) in &mut source.statements {
        let Statement::Value(body) = value else {
            unreachable!()
        };
        match key.as_str() {
            "memory.stores" => body[0]["writers"] = json!(["missing"]),
            "visibility.withhold" => body[0]["actor"] = json!("missing"),
            "memory.consolidation" => body["participants"] = json!(["missing"]),
            "memory.development" => body[0]["steps"][0]["when"]["minimum"] = json!(0),
            _ => unreachable!(),
        }
    }
    let faults = source.resolve(32).err().unwrap();
    assert_eq!(
        faults
            .0
            .into_iter()
            .map(|fault| fault.statement)
            .collect::<BTreeSet<_>>(),
        source.statements.into_keys().collect::<BTreeSet<_>>()
    );
    Ok(())
}

#[test]
fn personal_locations_name_exact_owners_without_widening_visibility() -> Result<()> {
    use kuru_core::{Relationship, RelationshipKind, visibility::Request};
    let mut mode = ModeDeclaration::reference(Mode::Ifs);
    assert_eq!(mode.statements["memory.personal"], Statement::None);
    let seeds = mode.resolve(32)?.roles.seeds();
    let id = |index: usize| seeds[index].id.clone();
    let relation = Relationship::new(RelationshipKind::Alliance, vec![id(1), id(0)])?;
    mode.statements.insert(
        "memory.stores".into(),
        Statement::Value(json!([
            {"name":"habits","readers":[id(1)],"writers":[id(0)]},
            {"name":"tasks","readers":[id(1)],"writers":[id(0)]}
        ])),
    );
    mode.statements.insert(
        "memory.personal".into(),
        Statement::Value(json!({
            "parts":[id(0)], "relationships":[relation], "stores":["habits"]
        })),
    );
    let profile = mode.resolve(32)?;
    let grant = |actor: &str| {
        profile.grant(Request {
            actor,
            phase: ActorPhase::Speak,
            scope: "project/one",
            session: "current",
            view: "main",
            completed_turns: 0,
        })
    };
    let writer = grant(&id(0))?;
    assert!(writer.personal_notes());
    assert!(writer.personal_store("habits"));
    assert!(!writer.personal_store("tasks"));
    assert_eq!(writer.writable_stores().count(), 2);
    assert!(!writer.readable_stores().any(|s| s == "habits"));
    assert!(writer.shared_store("habits", true).is_err());
    assert!(
        writer
            .shared_store("tasks", true)?
            .ends_with("/stores/tasks")
    );
    let reader = grant(&id(1))?;
    assert!(!reader.personal_notes());
    assert!(reader.personal_store("habits"));
    assert_eq!(reader.writable_stores().count(), 0);
    assert_eq!(reader.readable_stores().count(), 2);
    assert!(!grant(&id(2))?.uses_personal());
    assert!(grant(&relation.id)?.personal_notes());

    let relationships = std::slice::from_ref(&relation);
    profile.check_personal_identity(&id(0), &seeds, relationships)?;
    profile.check_personal_identity(&id(1), &seeds, relationships)?;
    profile.check_personal_identity(&relation.id, &seeds, relationships)?;
    assert!(
        profile
            .check_personal_identity(&relation.id, &seeds, &[])
            .is_err()
    );
    let mut other = seeds.clone();
    other[0].instruction.push_str("Different owner.");
    for owner in [id(0), id(2), relation.id.clone()] {
        assert!(
            profile
                .check_personal_identity(&owner, &other, relationships)
                .is_err()
        );
    }
    let mut forged = relation.clone();
    forged.id = id(2);
    for personal in [
        json!({}),
        json!({"parts":["other"]}),
        json!({"stores":["unknown"]}),
        json!({"relationships":[forged]}),
        json!({"relationships":[relation, relation]}),
        json!({"history":[id(0)]}),
    ] {
        mode.statements
            .insert("memory.personal".into(), Statement::Value(personal));
        assert!(mode.resolve(32).is_err_and(|failure| {
            failure
                .0
                .iter()
                .any(|error| error.statement == "memory.personal")
        }));
    }
    Ok(())
}

#[test]
fn recent_report_selection_and_visibility_require_valid_independent_choices() -> Result<()> {
    let mut mode = ModeDeclaration::builtin(Mode::Ifs);
    let built_in = mode.resolve(32)?;
    assert!(built_in.memory.timeline_readers().is_empty());
    let ids = built_in.roles.authored_order();
    for invalid in [json!([ids[0], ids[0]]), json!(["unknown-reporter"])] {
        mode.statements
            .insert("memory.timeline".into(), Statement::Value(invalid));
        assert!(
            mode.resolve(32)
                .is_err_and(|errors| errors.0.iter().any(|e| e.statement == "memory.timeline"))
        );
    }
    mode.statements
        .insert("memory.timeline".into(), Statement::Value(json!([ids[0]])));
    let visible = mode.resolve(32)?;
    assert_eq!(visible.memory.timeline_readers(), &ids[..1]);
    assert_eq!(visible.activation, built_in.activation);
    for (window, weight) in [(0, 0.5), (17, 0.5), (1, 0.0), (1, 1.0)] {
        mode.statements.insert(
            "facing.source".into(),
            Statement::Value(json!({
                "report_with_recent": {"window":window,"weight":weight}
            })),
        );
        assert!(mode.resolve(32).is_err());
    }
    mode.statements.insert(
        "facing.source".into(),
        Statement::Value(json!({
            "report_with_recent":{"window":2,"weight":0.5}
        })),
    );
    let policy = mode.resolve(32)?.activation;
    assert_eq!(policy.with_recent(0.25, &[]), 0.25);
    assert_eq!(policy.with_recent(0.25, &[1.0, 0.5]), 0.5);
    assert_eq!(built_in.activation.with_recent(0.25, &[1.0]), 0.25);
    Ok(())
}

#[test]
fn digest_sources_require_an_explicit_trigger_and_notes_grant() -> Result<()> {
    use kuru_core::{DigestTrigger, visibility::Request};

    let mut declaration = ModeDeclaration::reference(Mode::Ifs);
    let key = "memory.digests";
    assert!(declaration.resolve(16)?.memory.digests().is_none());
    declaration.statements.insert(key.into(), Statement::None);
    assert!(declaration.resolve(16)?.memory.digests().is_none());
    for invalid in [
        json!({"trigger":{"kind":"count","above":0},"substitute":true}),
        json!({"trigger":{"kind":"count","above":257},"substitute":true}),
        json!({"trigger":{"kind":"count","above":1}}),
        json!({"trigger":{"kind":"findings","codes":[]},"substitute":false}),
        json!({"trigger":{"kind":"findings","codes":["a","a"]},"substitute":false}),
        json!({"trigger":{"kind":"findings","codes":["bad code"]},"substitute":false}),
        json!({"trigger":{"kind":"count","above":1},"substitute":false,"include_peer":true}),
    ] {
        declaration
            .statements
            .insert(key.into(), Statement::Value(invalid));
        assert!(
            declaration
                .resolve(16)
                .is_err_and(|errors| errors.0.iter().any(|e| e.statement == key))
        );
    }
    declaration.statements.insert(
        key.into(),
        Statement::Value(json!({
            "trigger":{"kind":"findings","codes":["decision_settled","evidence_changed"]},
            "substitute":false,
        })),
    );
    let profile = declaration.resolve(16)?;
    let ids = profile.roles.authored_order();
    let request = Request {
        scope: "scope",
        session: "session",
        actor: &ids[0],
        completed_turns: 2,
        phase: ActorPhase::Dream,
        view: "dream",
    };
    let grant = profile.grant(request)?;
    let policy = grant.digests().unwrap();
    assert!(matches!(&policy.trigger, DigestTrigger::Findings { codes } if codes.len()==2));
    assert!(!policy.substitute);
    assert_eq!(
        ModeProfile::builtin(Mode::Ifs).grant(request)?.digests(),
        Some(policy)
    );
    declaration
        .statements
        .insert("visibility.notes".into(), Statement::None);
    assert!(declaration.resolve(16)?.grant(request)?.digests().is_none());
    Ok(())
}
