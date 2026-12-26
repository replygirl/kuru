//! Golden outputs use synthetic peers so an edit to one mode's roster cannot
//! silently assign a new policy revision to every other mode.
use super::{REVISIONS, digest};
use crate::{
    ActorPhase, FacingInput, FacingPolicy, Handoffs, Mode, ModeProfile, PriorActivation,
    RelationshipKind, RelationshipOrigin, WorkPolicy, canonical_peer_instruction,
    declaration::{ModeDeclaration, Statement},
    development::{self, Observations},
    edges::Signal,
    participation::Selection,
};
use anyhow::Result;
use serde_json::json;
use std::collections::BTreeMap;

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
    let plan = p.memory.consolidation_plan(&ids);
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
            digest(
                [
                    Handoffs::None,
                    Handoffs::Parts,
                    Handoffs::Workers,
                    Handoffs::Mixed {
                        parts: 1,
                        workers: 1,
                    },
                ]
                .map(|handoffs| WorkPolicy { handoffs, ..p.work }.validate().is_ok()),
            ),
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
        ("condition", {
            let rule = &p.conditions.pace["a"];
            let first = rule.tick(None, Some(1.0), false, 0);
            let next = rule.tick(Some(first), None, true, 0);
            let resting = rule.tick(Some(next), None, false, 0);
            digest((
                first,
                rule.audible(first),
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
