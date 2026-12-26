#![cfg(test)]
#![allow(
    clippy::unreachable,
    reason = "unexpected fixture variants must fail the test"
)]

use std::collections::BTreeMap;

use anyhow::Result;
use kuru_core::{
    ActorPhase, Mode, ModeProfile, Part,
    composition::{Axis, Composition, MAX_MEMBERS, Member, Parts, Source},
    declaration::{ModeDeclaration, Statement},
    visibility::Request,
};
use serde_json::json;

fn name() -> Mode {
    Mode::authored("workshop").unwrap()
}

fn pair() -> Composition {
    Composition {
        members: vec![
            Member {
                mode: Mode::Freudian,
                axes: Axis::ALL.to_vec(),
                parts: Some(Parts::Existing),
            },
            Member {
                mode: Mode::Jungian,
                axes: vec![Axis::Roles, Axis::Visibility],
                parts: Some(Parts::Own),
            },
        ],
        governs: BTreeMap::from([
            (Axis::Roles, Mode::Jungian),
            (Axis::Visibility, Mode::Freudian),
        ]),
        visibility: BTreeMap::new(),
    }
}

fn resolve(spec: &Composition, limit: usize) -> Result<ModeProfile> {
    let one = ModeProfile::builtin(Mode::Freudian);
    let two = ModeProfile::builtin(Mode::Jungian);
    spec.resolve(
        name(),
        &BTreeMap::from([
            (one.mode, Source::Standalone(&one)),
            (two.mode, Source::Standalone(&two)),
        ]),
        limit,
    )
}

#[test]
fn composition_qualifies_both_egos_and_keeps_distinct_namespaces() -> Result<()> {
    let spec = pair();
    let combined = resolve(&spec, 64)?;
    let round_trip: Composition = serde_json::from_value(serde_json::to_value(&spec)?)?;
    assert_eq!(
        combined.version([0; 32]),
        resolve(&round_trip, 64)?.version([0; 32])
    );
    assert!(combined.inspection.defaults.is_empty());
    assert!(!combined.roles.accepts_role("ego"));
    let mut expected = Vec::new();
    for (mode, storage) in [(Mode::Freudian, Mode::Freudian), (Mode::Jungian, name())] {
        let original = ModeProfile::builtin(mode);
        expected.extend(original.roles.authored_order());
        let ego = original
            .roles
            .seeds()
            .into_iter()
            .find(|p| p.role == "ego")
            .unwrap();
        let qualified = format!("{mode}:ego");
        assert!(combined.roles.required_roles().contains(&qualified));
        assert_eq!(
            combined
                .roles
                .seeds()
                .iter()
                .find(|p| p.id == ego.id)
                .unwrap()
                .role,
            qualified
        );
        assert_eq!(combined.storage_mode(&ego.id), storage);
        let locations = combined.locations("project/p", &ego.id)?;
        assert_eq!(
            locations == original.locations("project/p", &ego.id)?,
            mode == Mode::Freudian
        );
    }
    assert_eq!(combined.roles.authored_order(), expected);
    assert_eq!(combined.storage_mode("between"), name());
    let mut own = spec;
    own.members[0].parts = Some(Parts::Own);
    assert_ne!(
        combined.version([0; 32]),
        resolve(&own, 64)?.version([0; 32])
    );
    Ok(())
}

#[test]
fn composition_denies_unknown_duplicate_unsettled_and_unbounded_members() {
    let rejected = |spec: &Composition, limit, why: &str| {
        let error = resolve(spec, limit)
            .err()
            .expect("invalid composition was accepted")
            .to_string();
        assert!(
            error.contains("@workshop") && error.contains(why),
            "{error}"
        );
        if spec.members.len() <= MAX_MEMBERS {
            assert!(error.contains("freudian"), "{error}");
        }
    };
    let mut spec = pair();
    spec.members[1].parts = None;
    rejected(&spec, 64, "composition.parts");
    let mut spec = pair();
    spec.governs.remove(&Axis::Roles);
    rejected(&spec, 64, "Roles");
    let mut spec = pair();
    spec.governs.insert(Axis::Facing, Mode::Jungian);
    rejected(&spec, 64, "Facing");
    let mut spec = pair();
    spec.members[0].axes.retain(|a| *a != Axis::Peering);
    rejected(&spec, 64, "Peering");
    let mut spec = pair();
    spec.members.push(spec.members[0].clone());
    rejected(&spec, 64, "repeated");
    rejected(&pair(), 6, "part_limit");
    let mut spec = pair();
    spec.visibility.insert("absent".into(), Mode::Jungian);
    rejected(&spec, 64, "unknown identity");
    spec.members = vec![
        Member {
            mode: Mode::Ifs,
            axes: vec![Axis::Memory],
            parts: None
        };
        MAX_MEMBERS + 1
    ];
    rejected(&spec, 64, "composition.members");
}

#[test]
fn composition_catches_a_real_identity_collision_before_joining_roles() -> Result<()> {
    let original = ModeProfile::builtin(Mode::Freudian);
    let mut other = ModeDeclaration::reference(Mode::Jungian);
    let mut parts: Vec<Part> = serde_json::from_value(match &other.statements["roles.seeds"] {
        Statement::Value(v) => v.clone(),
        _ => unreachable!(),
    })?;
    parts[0].id = original.roles.seeds()[0].id.clone();
    other.statements.insert(
        "roles.order".into(),
        Statement::Value(json!(parts.iter().map(|p| &p.id).collect::<Vec<_>>())),
    );
    other
        .statements
        .insert("roles.seeds".into(), Statement::Value(json!(parts)));
    let other = other.resolve(64)?;
    let sources = BTreeMap::from([
        (original.mode, Source::Standalone(&original)),
        (other.mode, Source::Standalone(&other)),
    ]);
    let refusal = pair()
        .resolve(name(), &sources, 64)
        .err()
        .unwrap()
        .to_string();
    assert!(
        refusal.contains("composition.identity")
            && refusal.contains("freudian")
            && refusal.contains("jungian"),
        "{refusal}"
    );
    Ok(())
}

#[test]
fn composition_partial_memory_neither_inherits_defaults_nor_adds_actors() -> Result<()> {
    let mut choice = ModeDeclaration::reference(Mode::Freudian);
    let policy = Mode::authored("develop")?;
    choice.mode = policy;
    choice
        .statements
        .retain(|key, _| key.starts_with("memory."));
    choice
        .statements
        .insert("memory.proposals".into(), Statement::Value(json!(0)));
    let base = ModeProfile::builtin(Mode::Freudian);
    let mut spec = pair();
    spec.members[1] = Member {
        mode: policy,
        axes: vec![Axis::Memory],
        parts: None,
    };
    spec.governs = BTreeMap::from([(Axis::Memory, policy)]);
    let run = |partial: &ModeDeclaration| {
        spec.resolve(
            name(),
            &BTreeMap::from([
                (base.mode, Source::Standalone(&base)),
                (policy, Source::Partial(partial)),
            ]),
            64,
        )
    };
    let resolved = run(&choice)?;
    assert_eq!(resolved.roles.seeds(), base.roles.seeds());
    assert_eq!(
        resolved
            .memory
            .consolidation_plan(&base.roles.authored_order())
            .max_proposals_per_part,
        0
    );
    assert!(
        resolved
            .inspection
            .composition
            .as_ref()
            .unwrap()
            .identities
            .values()
            .all(|b| b.memory == policy)
    );
    let mut broken = choice.clone();
    broken.statements.remove("memory.proposals");
    assert!(
        run(&broken)
            .err()
            .unwrap()
            .to_string()
            .contains("memory.proposals")
    );
    broken = choice.clone();
    broken.statements.insert(
        "memory.join_histories".into(),
        Statement::Value(json!(true)),
    );
    assert!(run(&broken).is_err());
    broken = choice;
    broken
        .statements
        .insert("memory.proposals".into(), Statement::Value(json!(100)));
    assert!(
        run(&broken)
            .err()
            .unwrap()
            .to_string()
            .contains("memory.proposals")
    );
    Ok(())
}

#[test]
fn composition_applies_named_visibility_to_exactly_its_recipient() -> Result<()> {
    let a = ModeProfile::builtin(Mode::Freudian);
    let mut b = ModeDeclaration::reference(Mode::Jungian);
    b.statements
        .insert("visibility.history".into(), Statement::None);
    b.statements.insert(
        "visibility.withhold".into(),
        Statement::Value(json!([{"source":{"kind":"notes"},"id":"quiet"}])),
    );
    let b = b.resolve(64)?;
    let sources = BTreeMap::from([
        (a.mode, Source::Standalone(&a)),
        (b.mode, Source::Standalone(&b)),
    ]);
    let mut spec = pair();
    let selected = &a.roles.seeds()[0].id;
    spec.visibility.insert(selected.clone(), b.mode);
    let resolved = spec.resolve(name(), &sources, 64)?;
    for part in resolved.roles.seeds() {
        let grant = resolved.grant(Request {
            scope: "project/p",
            session: "s",
            view: "live",
            actor: &part.id,
            phase: ActorPhase::Deliberate,
            completed_turns: 0,
        })?;
        assert_eq!(grant.history(), part.id != *selected);
        assert_eq!(grant.notes(), part.id != *selected);
    }
    Ok(())
}

#[test]
fn composition_resolves_both_the_centre_and_session_condition_explicitly() -> Result<()> {
    let mut spec = pair();
    spec.members[1].axes.push(Axis::Flow);
    let make = |mode: Mode| -> Result<ModeProfile> {
        let mut declaration = ModeDeclaration::reference(mode);
        let id = ModeProfile::builtin(mode).roles.seeds()[0].id.clone();
        declaration.statements.insert(
            "units.centre".into(),
            Statement::Value(json!({"kind":"member","id":id})),
        );
        declaration.statements.insert("condition.frames".into(),
            Statement::Value(json!({"initial":"observe","choices":{"observe":mode.to_string()},"disclosed":false,"revisable":false})));
        Ok(declaration.resolve(64)?)
    };
    let one = make(Mode::Freudian)?;
    let two = make(Mode::Jungian)?;
    let sources = BTreeMap::from([
        (one.mode, Source::Standalone(&one)),
        (two.mode, Source::Standalone(&two)),
    ]);
    let reason = spec
        .resolve(name(), &sources, 64)
        .err()
        .unwrap()
        .to_string();
    assert!(reason.contains("Flow") && reason.contains("jungian") && reason.contains("freudian"));
    spec.governs.insert(Axis::Flow, one.mode);
    let first = spec.resolve(name(), &sources, 64)?;
    assert_eq!(first.units.centre, two.units.centre);
    assert_eq!(first.conditions.frames, one.conditions.frames);
    spec.governs.insert(Axis::Flow, two.mode);
    let second = spec.resolve(name(), &sources, 64)?;
    assert_eq!(second.units.centre, two.units.centre);
    assert_eq!(second.conditions.frames, two.conditions.frames);
    assert_ne!(first.conditions.frames, second.conditions.frames);
    assert_eq!(first.roles.seeds(), second.roles.seeds());
    Ok(())
}

#[test]
fn composition_checks_even_a_losing_partial_centre() -> Result<()> {
    let source = ModeProfile::builtin(Mode::Freudian);
    let mut partial = ModeDeclaration::reference(Mode::Jungian);
    let policy = Mode::authored("extra")?;
    partial.mode = policy;
    partial
        .statements
        .retain(|key, _| matches!(key.split('.').next(), Some("roles" | "units" | "models")));
    let mut spec = pair();
    spec.members[1] = Member {
        mode: policy,
        axes: vec![Axis::Roles],
        parts: Some(Parts::Own),
    };
    spec.governs = BTreeMap::from([(Axis::Roles, source.mode)]);
    let assemble = |declaration: &ModeDeclaration| {
        spec.resolve(
            name(),
            &BTreeMap::from([
                (source.mode, Source::Standalone(&source)),
                (policy, Source::Partial(declaration)),
            ]),
            64,
        )
    };
    assemble(&partial)?;
    partial.statements.insert(
        "units.centre".into(),
        Statement::Value(json!({"kind":"member","id":"nobody"})),
    );
    let error = assemble(&partial).err().unwrap().to_string();
    assert!(
        error.contains("units.centre") && error.contains("@extra"),
        "{error}"
    );
    Ok(())
}

#[test]
fn composition_preserves_the_governing_layout_and_rejects_unreachable_storage() -> Result<()> {
    use kuru_core::{DeclaredMemory, MemoryLayout};
    let mut first = ModeProfile::builtin(Mode::Freudian);
    first.memory = std::sync::Arc::new(DeclaredMemory {
        layout: MemoryLayout::Suffix {
            name: "archive".into(),
        },
        ..Default::default()
    });
    let second = ModeProfile::builtin(Mode::Jungian);
    let sources = BTreeMap::from([
        (first.mode, Source::Standalone(&first)),
        (second.mode, Source::Standalone(&second)),
    ]);
    let mut spec = pair();
    let resolved = spec.resolve(name(), &sources, 64)?;
    let id = &first.roles.seeds()[0].id;
    assert_eq!(
        resolved.locations("project/p", id)?,
        first.locations("project/p", id)?
    );
    spec.members[1].axes.push(Axis::Memory);
    spec.governs.insert(Axis::Memory, second.mode);
    let error = spec
        .resolve(name(), &sources, 64)
        .err()
        .unwrap()
        .to_string();
    assert!(
        error.contains("composition.storage")
            && first
                .roles
                .seeds()
                .iter()
                .any(|part| error.contains(&part.id)),
        "{error}"
    );
    Ok(())
}
