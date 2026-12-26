use std::collections::BTreeSet;

use anyhow::Result;
use kuru_core::{
    Mode, ModeProfile, ModeVersion, RelationshipKind,
    declaration::{ModeDeclaration, Statement},
};
use serde_json::json;

fn version(declaration: &ModeDeclaration) -> Result<ModeVersion> {
    Ok(declaration.resolve(32)?.version([0x13; 32]))
}

#[test]
fn every_declaration_and_its_defaults_participate_in_one_stable_profile_digest() -> Result<()> {
    let mut modes = BTreeSet::new();
    for mode in Mode::ALL {
        let reference = ModeDeclaration::builtin(mode);
        let expected = version(&reference)?;
        assert_eq!(ModeProfile::builtin(mode).version([0x13; 32]), expected);
        assert_eq!(expected.mode, mode);
        assert!(expected.label.is_none());
        assert_eq!(expected.prompts_sha256, "13".repeat(32));
        assert_eq!(expected.profile_sha256.len(), 64);
        assert!(modes.insert(expected.profile_sha256.clone()));
        let decoded = serde_json::from_slice(&serde_json::to_vec(&reference)?)?;
        assert_eq!(version(&decoded)?, expected);
        for key in reference.statements.keys() {
            let mut implicit = reference.clone();
            implicit.statements.remove(key);
            implicit.claims.remove(key);
            let result = version(&implicit)?;
            assert_ne!(result.profile_sha256, expected.profile_sha256, "{key}");
            assert_eq!(result.prompts_sha256, expected.prompts_sha256);
        }
    }
    Ok(())
}

#[test]
fn same_label_cannot_mask_changed_wording_or_selection() -> Result<()> {
    let mut declaration = ModeDeclaration::builtin(Mode::Ifs);
    declaration.version_label = Some("An author’s edition".into());
    let reference = version(&declaration)?;
    assert_eq!(reference.label, declaration.version_label);
    let profile = declaration.resolve(32)?;
    let ids = profile.roles.authored_order();
    let mut seeds = profile.roles.seeds();
    seeds[0].instruction.push_str(" Consider alternatives.");
    let mut edges = profile.peering.edges().clone();
    edges
        .0
        .get_mut(&RelationshipKind::Alliance)
        .unwrap()
        .instruction
        .push_str(" Ask why.");
    let mut plan = profile.memory.consolidation_plan(&ids);
    plan.prompt.push_str(" Emphasize decisions.");
    let mut seen = BTreeSet::from([reference.profile_sha256]);
    let mut effective = profile.clone();
    effective.units.roster.set = kuru_core::units::Set::Closed;
    assert!(seen.insert(effective.version([0x13; 32]).profile_sha256));
    for (key, value) in [
        ("units.roster", json!({"set":"open"})),
        ("roles.seeds", json!(seeds)),
        ("peering.relationships", json!(edges)),
        ("memory.consolidation", json!(plan)),
        (
            "memory.digests",
            json!({"trigger":{"kind":"count","above":16},"substitute":true}),
        ),
        ("memory.personal", json!({"parts":[ids[0]]})),
        (
            "memory.profile",
            json!({"readers":"active","writers":[],"proposals":false,"confirmed_only":true}),
        ),
        (
            "memory.profile",
            json!({"readers":"active","writers":[],"proposals":true,"confirmed_only":false}),
        ),
        ("memory.timeline", json!([ids[0]])),
        (
            "facing.source",
            json!({"report_with_recent":{"window":4,"weight":0.4}}),
        ),
        ("peering.direct", json!(false)),
        ("models.codex_parts", json!({&ids[0]: {"model":"alpha"}})),
        ("models.codex_parts", json!({&ids[0]: {"model":"beta"}})),
        (
            "models.codex_parts",
            json!({&ids[0]: {"model":"beta", "effort":"high"}}),
        ),
    ] {
        let mut changed = declaration.clone();
        changed
            .statements
            .insert(key.into(), Statement::Value(value));
        let resolved = changed.resolve(32)?;
        assert_eq!(resolved.roles.authored_order(), ids);
        let current = resolved.version([0x13; 32]);
        assert_eq!(current.label, reference.label);
        assert!(seen.insert(current.profile_sha256), "{key}");
        assert_eq!(current.prompts_sha256, reference.prompts_sha256);
    }
    for bad in ["", "  ", " extra", "two\nlines", "\x1b[2J", &"é".repeat(41)] {
        declaration.version_label = Some(bad.into());
        assert!(
            declaration
                .resolve(32)
                .is_err_and(|e| e.0.iter().any(|r| r.statement == "version_label"))
        );
    }
    Ok(())
}
