//! Pin the approved cast, grounds and authored changes. Unrelated policy
//! defaults and compiled revisions belong to the complete running version.
use anyhow::Result;
use kuru_core::{
    ActivationSource, ActorPhase, DirectionPriority, Mode, ModeProfile, ProfileAccess, ProfileRead,
    RelationshipKind, SpeakerPassing,
    declaration::ModeDeclaration,
    edges::{Direction, PublicVoice},
    interaction::TermsKind,
    visibility::Request,
};
use sha2::{Digest, Sha256};

fn authored_digest(mode: Mode) -> Result<String> {
    let mut profile = ModeDeclaration::builtin(mode);
    let reference = ModeDeclaration::reference(mode);
    profile
        .statements
        .retain(|key, value| key == "roles.seeds" || reference.statements.get(key) != Some(value));
    let mut canonical = serde_json::to_value(profile)?;
    canonical.sort_all_objects();
    Ok(Sha256::digest(serde_json::to_vec(&canonical)?)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn approved(mode: Mode, pin: &str) -> Result<()> {
    let declaration = ModeDeclaration::builtin(mode);
    let profile = ModeProfile::builtin(mode);
    let roster = profile.roles.seeds();
    assert_eq!(
        declaration.resolve(roster.len())?.inspection,
        profile.inspection
    );
    assert!(declaration.resolve(roster.len() - 1).is_err());
    assert!(profile.inspection.defaults.is_empty());
    assert_eq!(profile.activation.source, ActivationSource::Bid);
    assert_eq!(
        profile.activation.precedence,
        DirectionPriority::TargetThenBids
    );
    assert_eq!(profile.activation.passing, SpeakerPassing::BeforeText);
    assert_eq!(profile.activation.history, None);
    assert!(profile.memory.personal().is_none());
    assert_eq!(
        serde_json::to_value(profile.memory.profile())?,
        serde_json::json!({"readers":"active","writers":[],"proposals":true,"confirmed_only":true})
    );
    for part in &roster {
        for phase in [
            ActorPhase::Speak,
            ActorPhase::Deliberate,
            ActorPhase::Consult,
            ActorPhase::Compact,
            ActorPhase::Dream,
        ] {
            let grant = profile.grant(Request {
                actor: &part.id,
                phase,
                scope: "project",
                session: "one",
                completed_turns: 0,
                view: "main",
            })?;
            assert!(!grant.uses_personal_storage());
            let read = !matches!(phase, ActorPhase::Compact | ActorPhase::Dream);
            assert_eq!(grant.uses_personal(), read);
            assert_eq!(
                grant.profile(),
                ProfileAccess {
                    read: read.then_some(ProfileRead::Confirmed),
                    suggest: matches!(phase, ActorPhase::Speak | ActorPhase::Deliberate),
                    write: false,
                },
                "{} {phase:?}",
                part.name
            );
        }
    }
    assert_eq!(
        serde_json::to_value(profile.memory.digests())?,
        serde_json::json!({
            "trigger":{"kind":"findings","codes":["decision_settled", "evidence_changed"]},
            "substitute":false
        })
    );
    assert!(
        declaration
            .claims
            .values()
            .any(|c| c.disputed_because.is_some())
    );
    assert_eq!(authored_digest(mode)?, pin, "{mode}");
    Ok(())
}

#[test]
fn ifs_has_seven_registers_and_three_distinct_relationships() -> Result<()> {
    approved(
        Mode::Ifs,
        "0d4c7c93082abe92af43ebe13596472b18c9bb81a17b7800611d114717809ff8",
    )?;
    let profile = ModeProfile::builtin(Mode::Ifs);
    let ids = profile.roles.authored_order();
    assert_eq!(ids.len(), 7);
    assert_eq!(profile.roles.required_roles().len(), 4);
    assert_eq!(profile.roles.registers().len(), 7);
    assert!(profile.roles.registers()[&ids[0]].contains("curious"));
    let rule = profile.flow.opening().unwrap();
    assert_eq!(rule.first, [ids[0].clone(), ids[1].clone(), ids[5].clone()]);
    let incident = rule.invite("Should we roll back?", false, true);
    assert_eq!(
        incident.preferred,
        &[ids[4].clone(), ids[2].clone(), ids[5].clone()]
    );
    assert!(rule.invite("Should we roll back?", true, true).direct);
    let edges = profile.peering.edges();
    let protection = edges.rule(RelationshipKind::Protection)?;
    assert_eq!(protection.direction, Direction::FirstToOthers);
    assert_eq!(protection.public_voice, PublicVoice::MembersOnly);
    let opposing = edges.rule(RelationshipKind::Polarization)?;
    assert_eq!(
        opposing.conflict.as_ref().unwrap().terms,
        Some(TermsKind::Condition)
    );
    let alliance = edges.rule(RelationshipKind::Alliance)?;
    assert_eq!(alliance.public_voice, PublicVoice::Joint);
    assert_eq!(alliance.direction, Direction::Both);
    let source = &profile.inspection.declaration.claims["roles.seeds"];
    assert!(source.sources[0].contains("ifs-institute.com/"));
    assert_eq!(
        source.departure.as_ref().unwrap().rule,
        "runtime.equal_peers"
    );
    Ok(())
}

#[test]
fn polyvagal_uses_current_task_signals_across_three_equal_tendencies() -> Result<()> {
    use kuru_core::opening::Observation;

    let profile = ModeProfile::builtin(Mode::Polyvagal);
    let ids = profile.roles.authored_order();
    let [coordinate, act, pause] = ids.as_slice() else {
        panic!("expected three tendencies")
    };
    assert_eq!(profile.units.roster.set, kuru_core::units::Set::Closed);
    assert_eq!(profile.roles.required_roles().len(), 3);
    assert_eq!(profile.roles.registers().len(), 3);
    for (id, tone) in [(coordinate, "warm"), (act, "terse"), (pause, "low-demand")] {
        assert!(profile.roles.registers()[id].contains(tone));
    }
    let opening = profile.flow.opening().unwrap();
    assert!(opening.direct_address);
    assert_eq!(opening.first, ids[..2]);
    let list = opening.invite("List the current directory!", false, true);
    assert!(list.direct);
    assert_eq!(list.preferred, std::slice::from_ref(act));
    assert!(
        !opening
            .invite("Can we list files and then compare?", false, true)
            .direct
    );
    let plan = |request: &str| {
        let (invite, cue) = opening.plan(request, false, true);
        let cue = &opening.cues[cue.unwrap()];
        (
            invite.preferred,
            [coordinate, act, pause].map(|id| cue.weighted_bid(id, 1.0)),
        )
    };
    for (phrase, first, second, levels) in [
        (
            "Blocked, please slow down",
            pause,
            coordinate,
            [1.0, 0.5, 1.0],
        ),
        ("Migration failed", act, pause, [0.5, 1.0, 1.0]),
        ("More detail", coordinate, act, [1.0, 1.0, 0.5]),
    ] {
        let (invited, weights) = plan(phrase);
        assert_eq!(invited, [first.clone(), second.clone()]);
        assert_eq!(weights, levels);
    }
    let blocked = &opening.cues[opening.after(Observation::Blocked).unwrap()];
    let checked = &opening.cues[opening.after(Observation::Checked).unwrap()];
    assert_eq!(blocked.invite, std::slice::from_ref(pause));
    assert_eq!(checked.invite, std::slice::from_ref(coordinate));
    assert_eq!(
        [coordinate, act, pause].map(|id| blocked.weighted_bid(id, 1.0)),
        [0.5, 0.5, 1.0]
    );
    assert_eq!(
        [coordinate, act, pause].map(|id| checked.weighted_bid(id, 1.0)),
        [1.0; 3]
    );
    let claim = &profile.inspection.declaration.claims["roles.seeds"];
    assert_eq!(claim.sources.len(), 2);
    assert!(
        claim
            .disputed_because
            .as_deref()
            .unwrap()
            .contains("physiological")
    );
    assert_eq!(
        claim.departure.as_ref().unwrap().rule,
        "runtime.equal_peers"
    );
    approved(
        Mode::Polyvagal,
        "5a38cc85a264149962abca87fda9d6cd381ddc4720bbc10700e69a8fd984902d",
    )
}

#[test]
fn freudian_decisions_keep_competing_demands_until_a_compromise() -> Result<()> {
    approved(
        Mode::Freudian,
        "3b89784b09547f9562c7e04aa21bd299f4295e829fab7ea61744ecdb0fae2268",
    )?;
    let profile = ModeProfile::builtin(Mode::Freudian);
    let parts = profile.roles.seeds();
    assert_eq!(
        parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["Desire", "Reality", "Standards"]
    );
    assert_eq!(profile.roles.required_roles().len(), 3);
    assert_eq!(profile.roles.registers().len(), 3);
    assert!(profile.flow.participation().is_none());
    assert!(!profile.flow.opening().unwrap().direct_address);
    assert!(
        !profile
            .flow
            .opening()
            .unwrap()
            .invite("Choose a plan", false, true)
            .direct
    );
    let edges = profile.peering.edges();
    for kind in [
        RelationshipKind::Protection,
        RelationshipKind::Polarization,
        RelationshipKind::Alliance,
    ] {
        let rule = edges.rule(kind)?;
        assert_eq!(rule.direction, Direction::Both);
        assert_eq!(
            rule.public_voice,
            if kind == RelationshipKind::Alliance {
                PublicVoice::Joint
            } else {
                PublicVoice::MembersOnly
            }
        );
        if kind == RelationshipKind::Polarization {
            let conflict = rule.conflict.as_ref().unwrap();
            assert!(conflict.single_exchange);
            assert_eq!(conflict.terms, Some(TermsKind::Compromise));
            assert_eq!(conflict.scope, kuru_core::condition::Scope::Session);
            assert_eq!(
                conflict.endings,
                [kuru_core::interaction::Ending::Agreement].into()
            );
        } else {
            assert!(rule.conflict.is_none());
        }
    }
    let source = &profile.inspection.declaration.claims["roles.seeds"];
    assert!(source.sources[0].contains("gutenberg.org/"));
    assert!(
        source
            .disputed_because
            .as_ref()
            .unwrap()
            .contains("hidden motives")
    );
    assert_eq!(
        source.departure.as_ref().unwrap().rule,
        "runtime.equal_peers"
    );
    Ok(())
}

#[test]
fn jungian_counterposition_needs_a_check_to_settle_a_third_option() -> Result<()> {
    use kuru_core::{
        edges::Signal,
        participation::{Joins, ReturnRule, Scope, Shape},
    };

    let profile = ModeProfile::builtin(Mode::Jungian);
    let ids = profile.roles.authored_order();
    let parts = profile.roles.seeds();
    assert_eq!(
        parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["Continuity", "Interface", "Shadow", "Bridge", "Collective"]
    );
    assert_eq!(profile.roles.required_roles().len(), 5);
    for (id, cue) in ids.iter().zip([
        "present account",
        "audience",
        "counterexample",
        "third option",
        "source",
    ]) {
        assert!(profile.roles.registers()[id].contains(cue));
    }
    let opening = profile.flow.opening().unwrap();
    assert_eq!(opening.first, [ids[0].clone(), ids[2].clone()]);
    assert!(opening.invite("Your view?", true, false).direct);
    assert_eq!(
        profile.flow.participation().unwrap().shape,
        Shape::Shortlist {
            k: 2.try_into().unwrap(),
            scope: Scope::Initial,
            returns: ReturnRule::After(1.try_into().unwrap()),
            joins: Joins::Both
        }
    );
    let edges = profile.peering.edges();
    let pair = edges.rule(RelationshipKind::Polarization)?;
    assert_eq!(pair.public_voice, PublicVoice::MembersOnly);
    assert_eq!(
        pair.activate,
        [Signal::Report {
            at_least: 0.5,
            side: None
        }]
    );
    let conflict = pair.conflict.as_ref().unwrap();
    assert_eq!(conflict.scope, kuru_core::condition::Scope::Session);
    assert_eq!(conflict.terms, Some(TermsKind::TestedAlternative));
    assert_eq!(
        conflict.endings,
        [kuru_core::interaction::Ending::Agreement].into()
    );
    assert_eq!(
        edges.rule(RelationshipKind::Alliance)?.public_voice,
        PublicVoice::Joint
    );
    let claims = &profile.inspection.declaration.claims;
    assert_eq!(claims["roles.seeds"].sources.len(), 3);
    for (key, rule) in [
        ("roles.seeds", "runtime.identity"),
        ("memory.personal", "runtime.isolation"),
    ] {
        let claim = &claims[key];
        assert!(
            claim
                .sources
                .iter()
                .all(|url| url.starts_with("https://iaap.org/"))
        );
        assert!(claim.disputed_because.is_some());
        assert_eq!(claim.departure.as_ref().unwrap().rule, rule);
    }
    approved(
        Mode::Jungian,
        "121b8dbd1bf425b3b50b62579182e4021601097408cd02788e8da0f33604608b",
    )
}

#[test]
fn transactional_keeps_a_peer_for_each_answer_with_one_repair() -> Result<()> {
    let profile = ModeProfile::builtin(Mode::Transactional);
    let seeds = profile.roles.seeds();
    assert_eq!(
        seeds
            .iter()
            .map(|p| (p.name.as_str(), p.role.as_str()))
            .collect::<Vec<_>>(),
        [
            ("Inheritance", "parent"),
            ("Inquiry", "adult"),
            ("Spark", "child")
        ]
    );
    assert_eq!(profile.units.roster.set, kuru_core::units::Set::Closed);
    assert!(profile.units.roster.public_origin.is_none());
    let ids = profile.roles.authored_order();
    let opening = profile.flow.opening().unwrap();
    assert_eq!(opening.first, ids[..2]);
    assert!(opening.invite("Choose.", true, false).direct);
    assert_eq!(
        opening.invite("Another way?", false, false).preferred[0],
        ids[2]
    );
    let exchange = opening.exchange.as_ref().unwrap();
    assert!(exchange.repair);
    assert_eq!(exchange.responders.len(), 3);
    for (kind, peer) in ["precedent", "evidence", "alternative"].iter().zip(seeds) {
        assert_eq!(exchange.responders[*kind], peer.role);
        assert!(profile.roles.registers()[&peer.id].contains("Never invent a message"));
    }
    approved(
        Mode::Transactional,
        "904e078e0b9d695d0abcd598662c3c567e4c0d9eb69e5f95c894330c5303c8fd",
    )
}

#[test]
fn dialogical_preserves_distinct_sources_and_separates_speech_from_formation() -> Result<()> {
    let profile = ModeProfile::builtin(Mode::Dialogical);
    let seeds = profile.roles.seeds();
    assert_eq!(
        seeds
            .iter()
            .map(|p| (p.name.as_str(), p.role.as_str()))
            .collect::<Vec<_>>(),
        [
            ("Maker", "participant"),
            ("Successor", "future_reader"),
            ("Counterpart", "other_position"),
            ("Witness", "meta_position")
        ]
    );
    let ids = profile.roles.authored_order();
    let opening = profile.flow.opening().unwrap();
    assert_eq!(opening.first, ids[..2]);
    assert!(opening.invite("Choose.", true, false).direct);
    assert!(opening.exchange.is_none());
    assert_eq!(
        opening.invite("We still disagree.", false, false).preferred,
        [ids[3].clone(), ids[2].clone()]
    );
    assert_eq!(profile.units.roster.set, kuru_core::units::Set::KnownRoles);
    assert_eq!(
        profile.units.roster.public_origin.as_ref().unwrap().role,
        "participant"
    );
    for peer in seeds {
        assert!(profile.roles.registers()[&peer.id].contains("“make it easy to hand off”"));
    }
    let edges = profile.peering.edges();
    assert_eq!(
        edges.rule(RelationshipKind::Alliance)?.public_voice,
        PublicVoice::Joint
    );
    assert_eq!(
        edges.rule(RelationshipKind::Polarization)?.public_voice,
        PublicVoice::MembersOnly
    );
    approved(
        Mode::Dialogical,
        "9950142772da7c626b9131785765832f6a6d830220620038d9346859fa09907b",
    )
}
