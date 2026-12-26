use super::*;
use kuru_core::{
    Config, ConfigSnapshot,
    composition::{Axis, MAX_MEMBERS},
    declaration::ModeDeclaration,
};
use std::{fs, path::Path};

const COMBINED: &str = r#"version = 1
id = "combined"
title = "Shared workshop"

[[composition.members]]
mode = "@workshop"
axes = ["roles", "peering", "flow", "facing", "visibility", "memory"]
parts = "own"

[[composition.members]]
mode = "@limits"
axes = ["memory"]

[composition.governs]
memory = "@limits"
"#;

fn limits(proposals: usize) -> Result<String> {
    let mut file = String::from(
        "version = 1\nid = 'limits'\ntitle = 'Limits'\npartial = true\n[statements]\n",
    );
    for (key, choice) in ModeDeclaration::reference(Mode::Ifs).statements {
        if !key.starts_with("memory.") {
            continue;
        }
        let text = match choice {
            _ if key == "memory.proposals" => format!("{{ value = {proposals} }}"),
            Statement::None => "{ none = true }".to_owned(),
            Statement::Value(v) => format!(
                "{{ json = {} }}",
                toml::Value::String(serde_json::to_string(&v)?)
            ),
        };
        file.push_str(&format!("{key:?} = {text}\n"));
    }
    Ok(file)
}

fn load(root: &Path) -> Result<Config> {
    ConfigSnapshot::parse(None, root, None, Default::default())?.finalize(&Default::default())
}

#[test]
fn resolve_after_all_files_and_retain_the_reviewed_combination() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dir = root.path().join(".kuru/modes");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("a.toml"), COMBINED)?;
    fs::write(dir.join("b.toml"), EXAMPLE)?;
    let combined = Mode::authored("combined")?;
    let policy = Mode::authored("limits")?;
    let read = || load(root.path());
    let missing = read()?.mode_profile(combined).err().unwrap().to_string();
    assert!(
        missing.contains("composition.missing") && missing.contains("@limits"),
        "{missing}"
    );
    let partial = limits(0)?;
    let schema = jsonschema::validator_for(&serde_json::from_str::<Value>(SCHEMA)?)?;
    let valid = |source: &str| {
        schema.is_valid(
            &serde_json::to_value(toml::from_str::<toml::Value>(source).unwrap()).unwrap(),
        )
    };
    assert!(valid(COMBINED) && valid(&partial));
    assert!(!valid(&COMBINED.replace("parts = \"own\"", "")));
    assert!(!valid(&COMBINED.replace(
        "axes = [\"memory\"]",
        "axes = [\"memory\"]\nparts = \"own\""
    )));
    assert!(!valid(&format!("partial=true\n{COMBINED}")));
    fs::write(dir.join("c.toml"), &partial)?;
    let original = read()?;
    let catalog = &original.modes;
    assert_eq!(catalog.title(combined), "Shared workshop");
    assert_eq!(catalog.title(policy), "Limits");
    assert!(catalog.authored().any(|m| m == policy));
    assert_eq!(
        catalog.composition_summary(combined),
        Some("@workshop + @limits · memory by @limits")
    );
    assert_eq!(
        catalog.partial(policy).unwrap().missing_axes(),
        Axis::ALL
            .into_iter()
            .filter(|&a| a != Axis::Memory)
            .collect()
    );
    assert!(catalog.partial(combined).is_none());
    assert!(catalog.available().any(|m| m == combined));
    assert!(!catalog.available().any(|m| m == policy));
    assert!(catalog.generation(policy).is_none());
    assert!(
        original
            .mode_profile(policy)
            .err()
            .unwrap()
            .to_string()
            .contains("file.partial")
    );
    let generation = catalog.generation(combined).unwrap();
    fs::rename(dir.join("a.toml"), dir.join("z.toml"))?;
    assert_eq!(read()?.modes.generation(combined), Some(generation));
    fs::write(dir.join("c.toml"), limits(1)?)?;
    let updated = read()?;
    assert_ne!(updated.modes.generation(combined).unwrap(), generation);
    for (cfg, value) in [(&original, 0), (&updated, 1)] {
        let p = cfg.mode_profile(combined)?;
        assert_eq!(
            p.roles.authored_order(),
            ["workshop.maker", "workshop.reader"]
        );
        let combo = p.inspection.composition.unwrap();
        assert_eq!(combo.governors[&Axis::Memory], policy);
        assert_eq!(combo.identities["workshop.maker"].storage, combined);
        assert_eq!(
            p.memory
                .consolidation_plan(&p.roles.authored_order())
                .max_proposals_per_part,
            value
        );
    }
    fs::write(dir.join("d.toml"), partial)?;
    let conflict = read()?;
    let error = conflict.mode_profile(combined).err().unwrap().to_string();
    assert!(
        error.contains("file.conflict") && error.contains("@limits"),
        "{error}"
    );
    conflict.mode_profile(Mode::authored("workshop")?)?;
    Ok(())
}

#[test]
fn flat_members_and_explicit_precedence_are_required() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dir = root.path().join(".kuru/modes");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("b.toml"), EXAMPLE)?;
    fs::write(dir.join("c.toml"), limits(0)?)?;
    let combined = Mode::authored("combined")?;
    let excessive = format!(
        "{}{}",
        COMBINED.split("[composition.governs]").next().unwrap(),
        "[[composition.members]]\nmode='@limits'\naxes=['memory']\n".repeat(MAX_MEMBERS)
    );
    for (form, rule) in [
        (
            COMBINED.replace("@limits", "@combined"),
            "composition.nested",
        ),
        (COMBINED.replace("parts = \"own\"", ""), "composition.parts"),
        (
            COMBINED.replace("memory = \"@limits\"", ""),
            "composition.precedence",
        ),
        (COMBINED.replace("\"peering\", ", ""), "composition.missing"),
        (format!("partial = true\n{COMBINED}"), "file.composition"),
        (
            format!("version_label = 'ignored'\n{COMBINED}"),
            "file.composition",
        ),
        (COMBINED.replace("axes =", "unknown ="), "file.toml"),
        (excessive, "composition.members"),
    ] {
        fs::write(dir.join("a.toml"), form)?;
        let error = load(root.path())?
            .mode_profile(combined)
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains(rule), "{error}, expected {rule}");
    }
    rejected(COMBINED, "file.composition");
    rejected(&limits(0)?, "file.partial");
    rejected(
        &limits(0)?.replace("partial = true", ""),
        "runtime.part_limit",
    );
    Ok(())
}
