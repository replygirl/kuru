use kuru_core::{
    ConsolidationPlan, DeclaredMemory, MemoryPolicy, Mode, ModeProfile, RelationshipKind,
    development::{
        Condition, DevelopmentTrack, Finding, Observations, Stage, Stages, Step, Subject, evaluate,
        validate_stages,
    },
};
use std::sync::Arc;

fn fixture() -> (ModeProfile, DeclaredMemory, Finding) {
    let profile = ModeProfile::builtin(Mode::Freudian);
    let actors = profile.roles.authored_order();
    let finding = Finding {
        actor: actors[0].clone(),
        code: "ready".into(),
    };
    let plan = ConsolidationPlan {
        participants: vec![actors[2].clone()],
        phase: "review".into(),
        prompt: "Review your own recent observations.".into(),
        max_proposals_per_part: 0,
    };
    let development = vec![DevelopmentTrack {
        name: "track".into(),
        subject: Subject::Mode {},
        steps: vec![
            Step {
                standing: Default::default(),
                effects: vec![],
                when: Condition::CompletedTurns { minimum: 2 },
                plan: None,
            },
            Step {
                standing: Default::default(),
                effects: vec![],
                when: Condition::ElapsedSinceDream { seconds: 90 },
                plan: Some(ConsolidationPlan {
                    phase: "later".into(),
                    ..plan.clone()
                }),
            },
            Step {
                standing: Default::default(),
                effects: vec![],
                when: Condition::Finding {
                    finding: finding.clone(),
                },
                plan: None,
            },
        ],
    }];
    (
        profile,
        DeclaredMemory {
            development,
            consolidation: Some(plan),
            ..Default::default()
        },
        finding,
    )
}

#[test]
fn declaration_and_clock_replay_select_exactly_one_step_each_time() {
    let (mut profile, policy, finding) = fixture();
    let json = serde_json::to_vec(&policy).unwrap();
    let restored: DeclaredMemory = serde_json::from_slice(&json).unwrap();
    assert_eq!(restored, policy);
    profile.memory = Arc::new(restored.clone());
    profile.validate(16).unwrap();
    let plan = policy.consolidation_plan(&profile.roles.authored_order());
    let decide = |stages: &Stages, input: &Observations| {
        evaluate(&restored.development, stages, input, plan.clone()).unwrap()
    };
    let empty = Stages::default();
    for supplied in [
        Observations::at(10, None, 1),
        Observations::at(10, Some(0), 0),
    ] {
        assert!(evaluate(&[], &empty, &supplied, plan.clone()).is_err());
    }
    assert_eq!(decide(&empty, &Observations::at(100, None, 1)).0, empty);
    let (early, _) = decide(&empty, &Observations::at(100, Some(0), 2));
    assert_eq!(early["track"].index, 1);
    for now in [99, 100, 189] {
        let observed = Observations::at(now, Some(100), 2);
        assert_eq!(decide(&early, &observed), (early.clone(), plan.clone()));
    }
    let mut observed = Observations::at(190, Some(100), 2);
    let (later, selected) = decide(&early, &observed);
    assert_eq!(decide(&early, &observed), (later.clone(), selected.clone()));
    assert_eq!(selected.phase, "later");
    assert_eq!(later["track"].index, 2);
    assert_eq!(decide(&later, &observed).0, later);
    observed.findings.insert(finding.clone());
    let (finished, last) = decide(&later, &observed);
    assert_eq!(finished["track"].index, 3);
    assert_eq!(last, plan);
    assert_eq!(decide(&finished, &observed).0, finished);
    observed.findings.insert(Finding {
        actor: "unknown".into(),
        ..finding
    });
    assert!(evaluate(&policy.development, &early, &observed, plan).is_err());
}

#[test]
fn stages_plans_and_declarations_are_closed_and_scope_checked() {
    let (mut profile, policy, _) = fixture();
    let ids = profile.roles.authored_order();
    let mut members = ids[..2].to_vec();
    members.sort();
    for subject in [
        Subject::Part { id: ids[1].clone() },
        Subject::Theme {
            name: "theme".into(),
        },
        Subject::Relationship {
            kind: RelationshipKind::Alliance,
            members,
        },
    ] {
        let mut custom = policy.clone();
        custom.development[0].subject = subject.clone();
        profile.memory = Arc::new(custom.clone());
        profile.validate(16).unwrap();
        let stage = Stage {
            subject,
            index: 1,
            standing: Default::default(),
        };
        let stages = Stages::from([("track".into(), stage)]);
        validate_stages(&custom.development, &stages).unwrap();
        assert!(validate_stages(&policy.development, &stages).is_err());
    }
    for when in [
        Condition::CompletedTurns { minimum: 0 },
        Condition::ElapsedSinceDream { seconds: 0 },
        Condition::Finding {
            finding: Finding {
                actor: "foreign".into(),
                code: "ready".into(),
            },
        },
        Condition::Finding {
            finding: Finding {
                actor: ids[0].clone(),
                code: "../bad".into(),
            },
        },
    ] {
        let mut custom = policy.clone();
        custom.development[0].steps[0].when = when;
        profile.memory = Arc::new(custom);
        assert!(profile.validate(16).is_err());
    }
    for malformed in [
        r#"{"kind":"private-history","actor":"unknown"}"#,
        r#"{"kind":"completed-turns","minimum":5000000000}"#,
        r#"{"kind":"elapsed-since-dream","seconds":1,"text":"private"}"#,
    ] {
        assert!(serde_json::from_str::<Condition>(malformed).is_err());
    }
    let mut custom = policy.clone();
    custom.development[0].steps[1]
        .plan
        .as_mut()
        .unwrap()
        .max_proposals_per_part = 3;
    profile.memory = Arc::new(custom);
    assert!(profile.validate(16).is_err());
    let mut custom = policy.clone();
    custom.development[0].steps = vec![policy.development[0].steps[0].clone(); 256];
    profile.memory = Arc::new(custom);
    assert!(profile.validate(16).is_err());
    let mut custom = policy.clone();
    custom.development.push(DevelopmentTrack {
        name: "conflict".into(),
        ..custom.development[0].clone()
    });
    profile.memory = Arc::new(custom);
    assert!(profile.validate(16).is_err());
    for index in [0, 4] {
        let prior = Stages::from([(
            "track".into(),
            Stage {
                subject: Subject::Mode {},
                standing: Default::default(),
                index,
            },
        )]);
        assert!(validate_stages(&policy.development, &prior).is_err());
    }
}
