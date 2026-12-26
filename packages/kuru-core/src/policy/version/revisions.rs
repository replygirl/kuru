//! Golden outputs use synthetic peers so an edit to one mode's roster cannot
//! silently assign a new policy revision to every other mode.
use super::{REVISIONS, digest};
use crate::{
    ActorPhase, FacingInput, FacingPolicy, Handoffs, Mode, ModeProfile, Part, PriorActivation,
    Relationship, RelationshipKind, RelationshipOrigin, WorkPolicy, WorkerLimits,
    arrangement::{Arrangement, Progress},
    canonical_peer_instruction,
    condition::{Sample, Scope},
    declaration::{ModeDeclaration, Statement},
    development::{self, Observations},
    edges::{EdgeRule, Edges, Signal},
    interaction::{Conflict, ConflictRule, Ending},
    participation::{Selection, Shape},
};
use anyhow::Result;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

fn fixture() -> Result<ModeProfile> {
    let mut declaration = ModeDeclaration::empty(Mode::Ifs);
    let text = canonical_peer_instruction("Respond.")?;
    for (key, value) in [
        (
            "roles.seeds",
            json!([
                {"id":"b","name":"B","role":"role-b","instruction":text,"active":true},
                {"id":"a","name":"A","role":"role-a","instruction":text,"active":true},
                {"id":"s","name":"S","role":"state","instruction":"","active":true}
            ]),
        ),
        (
            "units.kinds",
            json!({"s":{"kind":"state","degree":0.5,"effect":{"raise":"a"}}}),
        ),
        (
            "condition.level",
            json!({
                "name":"load","minimum":-1.0,"maximum":1.0,"initial":0.0,
                "signals":{
                    "light":{"source":"surroundings","at_zero":-1.0,"at_one":1.0,
                        "ambient":{"value":0.5,"confidence":0.25}},
                    "effort":{"source":"body","at_zero":-0.5,"at_one":1.0}
                },
                "zones":[{"name":"open","from":-1.0},
                    {"name":"quiet","from":0.5,"limit":2,"withhold":["message"]}]
            }),
        ),
        (
            "condition.pace",
            json!({"a":{"baseline":0.25,"rise":0.125,"recovery":0.25,"threshold":0.5,"buildup":0.5}}),
        ),
        ("facing.source", json!({"report_or_draft":0.25})),
        ("facing.history", json!({"turns":2,"weight":0.5})),
        (
            "flow.participation",
            json!({"shape":{"shortlist":{"k":1,"scope":"turn","returns":"addressed","joins":"mail"}}}),
        ),
        (
            "memory.development",
            json!([{"name":"progress","subject":{"kind":"mode"},"steps":[{"when":{"kind":"completed-turns","minimum":1}}]}]),
        ),
    ] {
        declaration
            .statements
            .insert(key.into(), Statement::Value(value));
    }
    Ok(declaration.resolve(32)?)
}

fn decisions(p: &ModeProfile) -> Result<Vec<(&'static str, String)>> {
    let seeds = p.roles.seeds();
    let mut open = p.units.roster.clone();
    open.set = crate::units::Set::Open;
    let ids = vec!["b".to_owned(), "a".to_owned()];
    let live = ids.iter().cloned().collect();
    let relation = p.peering.relationship(
        &RelationshipOrigin::User,
        RelationshipKind::Alliance,
        ids.clone(),
        &live,
    )?;
    let edge = p.peering.edges().rule(relation.kind)?;
    let rules = &p.flow;
    let drafts = BTreeMap::from([("a".into(), "alpha".into()), ("b".into(), "beta".into())]);
    let contributions = rules
        .shared_contributions(&relation.id, Some(&relation), &drafts)
        .into_iter()
        .map(|c| (c.sender, c.text))
        .collect::<Vec<_>>();
    let participation = rules.participation().unwrap().resolve(0, None);
    let mut selected = ids.clone();
    participation.0.select(
        &mut selected,
        Selection {
            target: None,
            focus: Some("b"),
            focused_members: &[],
            previous: None,
            authored_order: &ids,
            missed: &BTreeMap::new(),
            activation: p.activation,
            history: &BTreeMap::new(),
            completed_turns: 0,
            speakers: None,
        },
    );
    let activation = BTreeMap::from([("a".into(), 0.75), ("b".into(), 0.5)]);
    let choose = |rule: &dyn FacingPolicy, target, focus, levels| -> Result<_> {
        let d = rule.choose(FacingInput {
            target,
            focus,
            live: &live,
            candidates: &live,
            activation: levels,
            previous_completed: Some("b"),
            authored_order: &ids,
        })?;
        Ok((d.speaker, d.reason, d.public_rule))
    };
    let plan = p.consolidation_plan(&ids);
    let keys = p.memory.state_keys("scope", p.mode);
    let develop = |turns| {
        development::evaluate(
            p.memory.development(),
            &BTreeMap::new(),
            &Observations::at(1, None, turns),
            plan.clone(),
        )
    };
    let contexts = [
        ActorPhase::Deliberate,
        ActorPhase::Consult,
        ActorPhase::Speak,
        ActorPhase::Dream,
        ActorPhase::Compact,
    ]
    .map(|phase| format!("{:?}", p.visibility.context_sources("a", phase)));
    Ok(vec![
        (
            "roles",
            digest((
                p.roles.authored_order(),
                p.roles.required_roles(),
                p.roles.accepts_role("role-a"),
                p.roles.accepts_role("absent"),
            )),
        ),
        (
            "units",
            digest((
                p.units.voiced("s"),
                p.units.voiced("a"),
                p.units.reachable("b", "a"),
                p.units.activation("a", Some(0.25), &seeds),
            )),
        ),
        (
            "roster",
            digest((
                p.units.roster.screen_role("role-a", &seeds).is_ok(),
                p.units.roster.screen_role("Planner", &seeds).is_ok(),
                open.screen_role("Planner", &seeds).is_ok(),
            )),
        ),
        (
            "peering",
            digest((
                p.peering.allows_direct("a", "b", &live),
                p.peering.allows_direct("a", "a", &live),
                p.peering.allows_direct("a", "c", &live),
                &relation,
            )),
        ),
        (
            "edges",
            digest((
                named(&seeds)?,
                edge.identity(&relation, "b", &[&seeds[0], &seeds[1]])?,
                edge.allows(&relation, "b", "b", "a"),
                edge.triggered(
                    &[Signal::Cue("cue".into())],
                    &relation,
                    "b",
                    Some("a cue"),
                    &activation,
                ),
            )),
        ),
        (
            "flow",
            digest((
                rules.initial_recipients(None, &ids),
                rules.initial_recipients(Some("b"), &ids),
                rules.next_recipients(&live),
                rules.consultation_recipients("b", &live),
                rules.added_input_recipients(&live),
                rules.contribution_senders(&live),
                contributions,
            )),
        ),
        ("participation", digest((participation, selected))),
        (
            "facing",
            digest((
                choose(p.facing.as_ref(), None, None, &activation)?,
                choose(p.facing.as_ref(), Some("a"), Some(("b", 1)), &activation)?,
                choose(p.facing.as_ref(), None, Some(("b", 1)), &activation)?,
                choose(
                    &crate::FacingDynamic::Continuity { margin: 0.5 },
                    None,
                    None,
                    &activation,
                )?,
            )),
        ),
        (
            "activation",
            digest((
                p.activation.current(None, true),
                p.activation.current(Some(0.0), true),
                p.activation.score(
                    0.25,
                    Some(PriorActivation {
                        completed_turn: 2,
                        value: 1.0,
                    }),
                    3,
                ),
                p.activation.precedence.applicable(
                    Some("a"),
                    Some(("b", 1)),
                    &BTreeMap::from([("b".into(), 1.0)]),
                ),
            )),
        ),
        (
            "work",
            digest((
                [
                    Handoffs::None,
                    Handoffs::Parts,
                    Handoffs::Workers,
                    Handoffs::Mixed {
                        parts: 1,
                        workers: 1,
                    },
                ]
                .map(|handoffs| {
                    (
                        WorkPolicy { handoffs, ..p.work }.validate().is_ok(),
                        handoffs.ceilings(7),
                    )
                }),
                p.work.workers,
                [(1, 1), (4, 4), (3, 5)]
                    .map(|(depth, fan_out)| WorkerLimits { depth, fan_out }.validate().is_ok()),
            )),
        ),
        (
            "visibility",
            digest((
                contexts,
                p.visibility.allows_delivery("a", "b", &live),
                p.visibility.allows_delivery("a", "z", &live),
            )),
        ),
        (
            "memory",
            digest((
                p.memory.identity_namespace("scope", p.mode, "a"),
                p.memory.transcript_namespace("scope", "s"),
                &keys.membership,
                keys.state_report("a"),
                &plan,
            )),
        ),
        ("development", digest((develop(0)?.0, develop(1)?.0))),
        ("arrangement", arrangement()?),
        ("conflict", conflict(&relation)?),
        ("condition", {
            let quantity = p.conditions.quantity.as_ref().unwrap();
            let ambient = quantity.evaluate(&BTreeMap::new())?;
            let supplied = quantity.evaluate(&BTreeMap::from([(
                "effort".into(),
                Sample {
                    value: 1.0,
                    confidence: 0.5,
                },
            )]))?;
            let restricted = [Shape::All, participation.0, Shape::FacingOnly]
                .map(|shape| supplied.1.restrict(shape));
            let rule = &p.conditions.pace["a"];
            let first = rule.tick(None, Some(1.0), false, 0);
            let next = rule.tick(Some(first), None, true, 0);
            let resting = rule.tick(Some(next), None, false, 0);
            digest((
                ambient,
                supplied,
                restricted,
                first,
                rule.audible(first),
                // A peer outside a directly addressed request recovers
                // instead of accumulating a withheld contribution.
                rule.tick(Some(first), None, false, 0),
                next,
                rule.audible(next),
                resting,
            ))
        }),
        ("agreement", {
            use crate::{
                condition::Scope,
                interaction::{Check, Conflict, ConflictRule, Ending, Terms, TermsKind},
            };
            let rule = ConflictRule {
                matter: "alternative".into(),
                scope: Scope::Session,
                endings: [Ending::Agreement].into(),
                terms: Some(TermsKind::TestedAlternative),
                single_exchange: false,
            };
            let terms = Terms::TestedAlternative {
                alternative: "Save".into(),
                check: "Read".into(),
            };
            let mut current = Conflict::open(&rule, &relation, "b")?;
            current.endorse(&rule, "b", terms.clone(), None)?;
            current.endorse(&rule, "a", terms.clone(), None)?;
            let open = current.clone();
            current.endorse(&rule, "b", terms, Some(Check::FileRead))?;
            digest((open, current))
        }),
        ("joint", {
            use crate::edges::{JointBid, PublicVoice};
            let offer = |level| JointBid {
                level,
                relationship: relation.id.clone(),
                statement: "First save the log.".into(),
            };
            let mut bids = BTreeMap::from([("a".into(), offer(0.75))]);
            let mut rule = edge.clone();
            rule.public_voice = PublicVoice::Joint;
            let partial = rule.agreement(&relation, &bids).is_none();
            bids.insert("b".into(), offer(0.5));
            digest((
                partial,
                edge.agreement(&relation, &bids),
                rule.agreement(&relation, &bids),
            ))
        }),
        ("task_cues", {
            use crate::opening::{Observation, Opening};
            let rule: Opening = serde_json::from_value(serde_json::json!({"cues":[
                {"phrases":["slow down"],"invite":["a"],"weights":{"b":25}},
                {"observed":"blocked","invite":["b"]}
            ]}))?;
            let cause = rule.plan("Please slow down.", false, false).1;
            digest((
                cause,
                rule.after(Observation::Blocked),
                rule.after(Observation::Checked),
                rule.cues[0].weighted_bid("b", 0.8),
                rule.cues[0].weighted_bid("a", 1.0),
                Observation::Checked.max(Observation::Blocked),
            ))
        }),
        ("opening", {
            let rule = crate::opening::Opening {
                exchange: None,
                direct_address: true,
                first: vec!["a".into(), "c".into()],
                cues: vec![crate::opening::Cue {
                    phrases: vec!["act".into()],
                    invite: vec!["b".into()],
                    direct: true,
                    observed: None,
                    weights: BTreeMap::new(),
                }],
            };
            let initial = rule.invite("fact", false, true);
            let action = rule.invite("Act!", false, false);
            let mention = rule.invite("act later", false, false);
            let priority = crate::DirectionPriority::TargetThenBids;
            let focus = Some(("b", 1));
            digest((
                initial.preferred,
                initial.direct,
                action.preferred,
                action.direct,
                mention.preferred,
                mention.direct,
                priority.applicable(None, focus, &BTreeMap::new()),
                priority.applicable(
                    None,
                    focus,
                    &BTreeMap::from([("a".into(), 0.5), ("b".into(), 0.5)]),
                ),
            ))
        }),
    ])
}

/// A named kind, with the combination its exact members speak in.
fn named(seeds: &[Part]) -> Result<String> {
    let kind = RelationshipKind::try_from("chorus".to_owned())?;
    let relation = Relationship::new(kind, vec!["b".into(), "a".into()])?;
    let rule: EdgeRule = serde_json::from_value(json!({
        "instruction":"Answer in turn.",
        "sides":{"first":"opening","others":"response"},
        "direction":"first_to_others",
        "blends":[{"name":"pair","members":{
            "a":{"degree":0.25,"expression":"Respond."},
            "b":{"degree":0.75,"expression":"Open."}
        }}]
    }))?;
    let rules = Edges(BTreeMap::from([(kind, rule)]));
    rules.validate()?;
    let rule = rules.rule(kind)?;
    Ok(digest((
        rule.identity(&relation, "b", &[&seeds[0], &seeds[1]])?,
        rule.blend(&relation),
        rule.side("a", "b"),
        rule.allows(&relation, "b", "b", "a"),
        rule.allows(&relation, "b", "a", "b"),
    )))
}

fn arrangement() -> Result<String> {
    let layout: Arrangement = serde_json::from_value(json!({
        "order":{"tiers":[{"unit":"a"},{"unit":"b"}],"return_after":3},
        "regions":{},
        "links":[
            {"from":{"unit":"a"},"to":{"unit":"b"},"strength":0.25,
                "effect":{"reach":{"distance":0.5}},"on_report":{"at_least":0.5,"by":0.25}},
            {"from":{"unit":"a"},"to":{"unit":"b"},"strength":0.5,"effect":"suppress"},
            {"from":{"unit":"a"},"to":{"unit":"b"},"strength":0.5,"effect":"release"},
            {"from":{"unit":"a"},"to":{"unit":"b"},"strength":0.5,"effect":"raise"},
            {"from":{"unit":"a"},"to":{"unit":"b"},"strength":0.5,"effect":"charge"}
        ],
        "outside":[{"party":"person","unit":"b","on_input":0.5,"after_reply":0.25}]
    }))?;
    let peers =
        |ids: &[&str]| -> BTreeSet<String> { ids.iter().map(|id| (*id).to_owned()).collect() };
    let start = Progress::default();
    let reports = BTreeMap::from([("a".to_owned(), 0.75)]);
    let (rest, settled) = layout.settle(&start, Some(1), &reports, Some("b"));
    let coupled = [&start, &rest].map(|progress| {
        let mut levels = BTreeMap::from([("a".to_owned(), 0.75), ("b".to_owned(), 0.5)]);
        let events = layout.influence(progress, &peers(&["b"]), &mut levels, true);
        (levels, events)
    });
    Ok(digest((
        layout.tier("other"),
        [
            layout.opportunity(&start, &peers(&["a", "b", "other"]), None),
            layout.opportunity(&start, &peers(&["b", "other"]), Some(0)),
            layout.opportunity(&rest, &peers(&["a", "b", "other"]), None),
            layout.opportunity(&rest, &peers(&["a", "other"]), Some(1)),
            layout.opportunity(&rest, &peers(&["a"]), Some(1)),
            layout.opportunity(&start, &peers(&["a"]), Some(1)),
        ],
        [&start, &rest].map(|progress| layout.blocked(progress, "a", "b")),
        coupled,
        &rest,
        settled,
        layout.settle(&rest, Some(0), &reports, None),
    )))
}

/// Each ending with the actions that settle it, and one that cannot count.
fn conflict(relation: &Relationship) -> Result<String> {
    let mut records = Vec::new();
    for (ending, actors) in [
        (Ending::Agreement, vec!["b", "a"]),
        (Ending::Confrontation, vec!["a", "b"]),
        (Ending::Limit, vec!["a"]),
        (Ending::ThirdPosition, vec![relation.id.as_str()]),
    ] {
        let rule = ConflictRule {
            matter: "speed".into(),
            scope: Scope::Session,
            endings: [ending].into(),
            terms: None,
            single_exchange: false,
        };
        let mut state = Conflict::open(&rule, relation, "b")?;
        let refused = if ending == Ending::ThirdPosition {
            "a"
        } else {
            relation.id.as_str()
        };
        assert!(state.act(&rule, refused, ending).is_err());
        for actor in actors {
            state.act(&rule, actor, ending)?;
            records.push(state.clone());
        }
        assert_eq!(state.ending(), Some(ending));
    }
    Ok(digest(records))
}

#[test]
fn changed_behavior_requires_a_new_policy_revision() -> Result<()> {
    let mut p = fixture()?;
    let observed = decisions(&p)?;
    let revisions = observed
        .iter()
        .map(|(n, h)| (*n, h.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(revisions, REVISIONS);
    let expected = p.profile_digest(REVISIONS);
    // Simulate an updated compiled decision for identical declared inputs.
    p.facing = std::sync::Arc::new(crate::FacingDynamic::Continuity { margin: 0.5 });
    let changed = decisions(&p)?;
    let changed = changed
        .iter()
        .map(|(n, h)| (*n, h.as_str()))
        .collect::<Vec<_>>();
    let original = fixture()?;
    assert_ne!(original.profile_digest(&changed), expected);
    Ok(())
}
