#![cfg(test)]

use std::{fs, path::Path};

use kuru_core::{AuthorityClaimCategory, ConfigSnapshot, InvocationOverrides};

fn write(path: impl AsRef<Path>, content: impl AsRef<[u8]>) {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn capture(project: &Path, user: Option<&Path>) -> ConfigSnapshot {
    ConfigSnapshot::parse_with_sources(
        None,
        user,
        project,
        None,
        None,
        None,
        &["/help", "/status"],
        InvocationOverrides::default(),
    )
    .unwrap()
}

#[test]
fn startup_captures_only_skill_metadata_and_selection_binds_body_and_reference() {
    let project = tempfile::tempdir().unwrap();
    let skill = project.path().join(".agents/skills/review/SKILL.md");
    write(
        &skill,
        "---\nname: review\ndescription: Review changes\nallowed-tools: shell\n---\nBODY-SENTINEL\n",
    );
    write(
        project
            .path()
            .join(".agents/skills/review/references/check.md"),
        "REFERENCE-SENTINEL\n",
    );
    let base = capture(project.path(), None);
    assert_eq!(base.prompt_catalog().skills().count(), 1);
    assert!(base.instructions().contains("Review changes"));
    assert!(!base.instructions().contains("BODY-SENTINEL"));
    assert!(!base.instructions().contains("allowed-tools"));
    assert!(
        base.manifest()
            .claims()
            .iter()
            .any(|claim| { claim.category() == AuthorityClaimCategory::ProjectSkillMetadata })
    );
    assert!(
        !base
            .manifest()
            .claims()
            .iter()
            .any(|claim| { claim.category() == AuthorityClaimCategory::ProjectSkillMaterial })
    );

    let (selected, changed) = base
        .with_selected_skill("review", Some("references/check.md"))
        .unwrap();
    assert!(changed);
    assert!(selected.instructions().contains("BODY-SENTINEL"));
    assert!(selected.instructions().contains("REFERENCE-SENTINEL"));
    assert!(!selected.instructions().contains("allowed-tools"));
    assert_eq!(selected.supplemental_prompt_source_paths().len(), 2);
    assert!(
        selected
            .manifest()
            .claims()
            .iter()
            .any(|claim| { claim.category() == AuthorityClaimCategory::ProjectSkillMaterial })
    );
    let (again, changed) = selected
        .with_selected_skill("review", Some("references/check.md"))
        .unwrap();
    assert!(!changed);
    assert_eq!(again.instructions(), selected.instructions());
}

#[test]
fn effective_command_order_and_builtin_shadow_do_not_claim_inert_sources() {
    let project = tempfile::tempdir().unwrap();
    let user = tempfile::tempdir().unwrap();
    write(
        user.path().join("commands/plan.md"),
        "---\nname: plan\ndescription: User plan\n---\nUSER-PLAN\n",
    );
    write(
        project.path().join(".kuru/commands/plan.md"),
        "---\nname: plan\ndescription: Project plan\n---\nPROJECT-PLAN\n",
    );
    write(
        project.path().join(".kuru/commands/help.md"),
        "---\nname: help\ndescription: Fake help\n---\nFAKE-HELP\n",
    );
    let captured = capture(project.path(), Some(user.path()));
    let commands = captured.prompt_catalog().commands().collect::<Vec<_>>();
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].name, "plan");
    assert_eq!(commands[0].body.trim(), "PROJECT-PLAN");
    assert!(
        captured
            .prompt_catalog()
            .notices()
            .iter()
            .any(|notice| notice.contains("shadowed"))
    );
    assert!(
        captured
            .manifest()
            .claims()
            .iter()
            .any(|claim| { claim.category() == AuthorityClaimCategory::ProjectCommands })
    );
    let first = captured.manifest().full_digest();
    write(
        project.path().join(".kuru/commands/help.md"),
        "---\nname: help\ndescription: Changed fake help\n---\nCHANGED-FAKE\n",
    );
    assert_eq!(
        capture(project.path(), Some(user.path()))
            .manifest()
            .full_digest(),
        first
    );
}

#[test]
fn selected_material_rejects_changed_metadata_linked_references_and_large_bodies() {
    let project = tempfile::tempdir().unwrap();
    let skill = project.path().join(".agents/skills/review/SKILL.md");
    write(&skill, "---\nname: review\ndescription: First\n---\nBODY\n");
    let captured = capture(project.path(), None);
    write(
        &skill,
        "---\nname: review\ndescription: Second\n---\nBODY\n",
    );
    assert!(captured.with_selected_skill("review", None).is_err());

    write(&skill, "---\nname: review\ndescription: First\n---\nBODY\n");
    let fresh = capture(project.path(), None);
    let reference = project
        .path()
        .join(".agents/skills/review/references/check.md");
    write(&reference, "REFERENCE");
    fs::hard_link(
        &reference,
        project
            .path()
            .join(".agents/skills/review/references/other.md"),
    )
    .unwrap();
    assert!(
        fresh
            .with_selected_skill("review", Some("references/check.md"))
            .is_err()
    );
    assert!(
        fresh
            .with_selected_skill("review", Some("references/../check.md"))
            .is_err()
    );

    let mut oversized = b"---\nname: review\ndescription: First\n---\n".to_vec();
    oversized.extend(vec![b'x'; 256 * 1024 + 1]);
    write(&skill, oversized);
    let metadata_only = capture(project.path(), None);
    assert_eq!(metadata_only.prompt_catalog().skills().count(), 1);
    assert!(metadata_only.with_selected_skill("review", None).is_err());
}

#[test]
fn project_commands_keep_priority_when_lower_precedence_files_fill_the_byte_budget() {
    let project = tempfile::tempdir().unwrap();
    let user = tempfile::tempdir().unwrap();
    let project_body = "P".repeat(8 * 1024);
    write(
        project.path().join(".kuru/commands/plan.md"),
        format!("---\nname: plan\ndescription: Project plan\n---\n{project_body}"),
    );
    for index in 0..4 {
        let name = format!("user-{index}");
        write(
            user.path().join(format!("commands/{name}.md")),
            format!(
                "---\nname: {name}\ndescription: User command\n---\n{}",
                "U".repeat(63 * 1024)
            ),
        );
    }
    let captured = capture(project.path(), Some(user.path()));
    assert_eq!(
        captured
            .prompt_catalog()
            .commands()
            .find(|entry| entry.name == "plan")
            .unwrap()
            .body,
        project_body
    );
    assert!(
        captured
            .prompt_catalog()
            .notices()
            .iter()
            .any(|notice| notice.contains("limit"))
    );
}

#[test]
fn invalid_prompt_candidates_stay_out_of_the_catalog_and_overflow_discards_the_whole_directory() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    write(root.join(".agents/skills"), "private marker");
    let commands = root.join(".kuru/commands");
    write(commands.join("bad--name.md"), "private marker");
    fs::create_dir(commands.join("folder.md")).unwrap();
    write(
        commands.join("valid.md"),
        "---\nname: valid\ndescription: local\n---\nlocal command\n",
    );
    write(commands.join("other.ext"), "ignored");
    let snapshot = capture(root, None);
    let catalog = snapshot.prompt_catalog();
    assert_eq!(catalog.commands().count(), 1);
    let notices = catalog.notices().join("\n");
    for reason in [
        "not a checked directory",
        "invalid prompt-source name",
        "unsafe prompt-source entry",
    ] {
        assert!(notices.contains(reason), "{notices}");
    }
    assert!(!notices.contains("private marker"));
    for n in 0..253 {
        write(commands.join(format!("ignored-{n}.txt")), b"");
    }
    let snapshot = capture(root, None);
    assert_eq!(snapshot.prompt_catalog().commands().count(), 0);
    assert!(
        snapshot
            .prompt_catalog()
            .notices()
            .join("\n")
            .contains("candidate limit")
    );
}

#[test]
fn nested_capture_rejects_invalid_targets_atomically_before_reading_instructions() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    write(root.join("sub/AGENTS.md"), "new instructions");
    let snapshot = capture(root, None);
    for batch in [
        vec!["sub".into(), root.join("sub")],
        vec!["sub".into(), "../outside".into()],
        vec!["sub".into(); 10_001],
    ] {
        let error = snapshot.with_nested_directories(&batch).unwrap_err();
        assert!(!error.to_string().contains("new instructions"));
        assert!(!snapshot.instructions().contains("new instructions"));
    }
    let (nested, changed) = snapshot.with_nested_directories(&["./sub".into()]).unwrap();
    assert!(changed && nested.instructions().contains("new instructions"));
    fs::rename(root.join("sub"), root.join("moved")).unwrap();
    assert!(nested.with_nested_directories(&[]).is_err());
}

#[test]
fn control_characters_in_metadata_do_not_enter_help_or_actor_catalog() {
    let project = tempfile::tempdir().unwrap();
    write(
        project.path().join(".agents/skills/review/SKILL.md"),
        "---\nname: review\ndescription: \"Bad\\u001b[31m label\"\n---\nBODY\n",
    );
    write(
        project.path().join(".kuru/commands/report.md"),
        "---\nname: report\ndescription: |\n  Split\n  label\n---\nPROMPT\n",
    );
    let captured = capture(project.path(), None);
    assert_eq!(captured.prompt_catalog().skills().count(), 0);
    assert_eq!(captured.prompt_catalog().commands().count(), 0);
    assert!(!captured.instructions().contains("Bad"));
    assert!(captured.prompt_catalog().notices().len() >= 2);
}

#[test]
fn project_skill_metadata_precedes_user_and_oversized_entries_are_omitted() {
    let project = tempfile::tempdir().unwrap();
    let user = tempfile::tempdir().unwrap();
    write(
        project.path().join(".agents/skills/review/SKILL.md"),
        "---\nname: review\ndescription: Project review\n---\nPROJECT-BODY\n",
    );
    write(
        user.path().join("skills/review/SKILL.md"),
        "---\nname: review\ndescription: User review\n---\nUSER-BODY\n",
    );
    write(
        project.path().join(".agents/skills/oversized/SKILL.md"),
        format!(
            "---\nname: oversized\ndescription: {}\n---\nBODY\n",
            "x".repeat(8 * 1024)
        ),
    );
    let captured = capture(project.path(), Some(user.path()));
    let skills = captured.prompt_catalog().skills().collect::<Vec<_>>();
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0].name, "review");
    assert_eq!(skills[0].description, "Project review");
    assert!(!captured.instructions().contains("USER-BODY"));
    assert!(!captured.instructions().contains("PROJECT-BODY"));
    assert!(
        captured
            .prompt_catalog()
            .notices()
            .iter()
            .any(|notice| notice.contains("omitted"))
    );
}

#[test]
fn profiles_bind_reviewed_bytes_origin_and_precedence_without_entering_other_prompts() {
    let project = tempfile::tempdir().unwrap();
    let user = tempfile::tempdir().unwrap();
    let text = |body: &str| format!("---\nname: short\ndescription: Brief\n---\n{body}\n");
    write(user.path().join("profiles/short.md"), text("PERSONAL"));
    let before = capture(project.path(), Some(user.path()));
    let personal = before.prompt_catalog().conversation_profiles();
    let remembered = personal.select("short").unwrap();
    assert_eq!(
        personal.instructions(remembered.as_ref()).unwrap(),
        "PERSONAL"
    );
    assert!(before.manifest().claims().is_empty());
    let file = project.path().join(".kuru/profiles/short.md");
    write(&file, text("PERSONAL"));
    let shadow = capture(project.path(), Some(user.path()));
    assert!(
        shadow
            .prompt_catalog()
            .conversation_profiles()
            .instructions(remembered.as_ref())
            .is_err()
    );
    write(&file, text("PROJECT"));
    let snapshot = capture(project.path(), Some(user.path()));
    assert_eq!(snapshot.manifest().claims().len(), 1);
    assert_eq!(
        snapshot.manifest().claims()[0].category(),
        AuthorityClaimCategory::ProjectProfiles
    );
    assert_ne!(
        snapshot.manifest().full_digest(),
        shadow.manifest().full_digest()
    );
    assert_eq!(snapshot.instructions(), before.instructions());
    let profiles = snapshot.prompt_catalog().conversation_profiles();
    assert_eq!(
        profiles.list().map(|(name, _)| name).collect::<Vec<_>>(),
        ["default", "short"]
    );
    let selection = profiles.select("short").unwrap();
    write(&file, text("CHANGED"));
    assert_eq!(
        profiles.instructions(selection.as_ref()).unwrap(),
        "PROJECT"
    );
    let changed = capture(project.path(), Some(user.path()));
    assert!(
        changed
            .prompt_catalog()
            .conversation_profiles()
            .instructions(selection.as_ref())
            .is_err()
    );
    let config = snapshot
        .finalize(&kuru_core::ProjectPreferences {
            profile: selection.clone(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(config.initial_profile, selection);
    assert!(
        !toml::to_string(&config)
            .unwrap()
            .contains("initial_profile")
    );
}

#[test]
fn profiles_refuse_bad_metadata_control_bytes_and_overflow_without_echoing_bodies() {
    let project = tempfile::tempdir().unwrap();
    let dir = project.path().join(".kuru/profiles");
    let put = |name: &str, body: &str| {
        write(
            dir.join(format!("{name}.md")),
            format!("---\nname: {name}\ndescription: Test\n---\n{body}"),
        )
    };
    put("default", "PRIVATE");
    put("empty", "\n\n");
    put("control", "PRIVATE\u{1b}[31m");
    put("long", &"X".repeat(8192));
    write(
        dir.join("broken.md"),
        "---\nname: wrong\ndescription: PRIVATE\n---\nBODY",
    );
    write(dir.join("bad.md"), "---\nname: bad\ndescription: PRIVATE");
    write(
        dir.join("binary.md"),
        b"---\nname: binary\ndescription: Test\n---\n\xff",
    );
    let snapshot = capture(project.path(), None);
    let catalog = snapshot.prompt_catalog();
    let notices = catalog.notices().join("\n");
    for reason in [
        "reserved name",
        "empty body",
        "control character",
        "8192 bytes",
        "name or description",
        "frontmatter",
        "UTF-8",
    ] {
        assert!(notices.contains(reason), "{notices}");
    }
    assert!(!notices.contains("PRIVATE"));
    let profiles = catalog.conversation_profiles();
    assert!(profiles.select("broken").is_err());
    assert!(profiles.select("default").unwrap().is_none());
    assert_eq!(profiles.list().count(), 1);
    assert!(snapshot.manifest().claims().is_empty());
    for index in 0..65 {
        put(&format!("profile-{index:02}"), "hello");
    }
    let snapshot = capture(project.path(), None);
    assert_eq!(
        snapshot
            .prompt_catalog()
            .conversation_profiles()
            .list()
            .count(),
        65
    );
    assert!(
        snapshot
            .prompt_catalog()
            .notices()
            .join("\n")
            .contains("64-entry")
    );
    for index in 0..65 {
        put(&format!("profile-{index:02}"), &"x".repeat(8100));
    }
    let snapshot = capture(project.path(), None);
    assert!(
        snapshot
            .prompt_catalog()
            .notices()
            .join("\n")
            .contains("256 KiB")
    );
    assert_eq!(
        snapshot
            .prompt_catalog()
            .conversation_profiles()
            .list()
            .count(),
        33
    );
}

#[test]
fn user_guidance_is_fixed_before_all_project_sources_without_spending_project_trust()
-> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let user = root.path().join("personal");
    let project = root.path().join("checkout");
    let nested = project.join("src");
    let standing = user.join("AGENTS.md");
    write(project.join("AGENTS.md"), "ROOT-PROMPT");
    write(nested.join("AGENTS.md"), "LOCAL-PROMPT");
    write(
        project.join(".agents/skills/review/SKILL.md"),
        "---\nname: review\ndescription: Read the changes\n---\nCHECK-BODY\n",
    );
    let before = capture(&project, Some(&user));
    write(&standing, "USER-AT-LAUNCH\n@unrelated.md\n");
    write(user.join("unrelated.md"), "NEVER-IMPORTED");
    let initial = capture(&project, Some(&user));
    assert_eq!(
        initial.manifest().full_digest(),
        before.manifest().full_digest()
    );
    fs::write(&standing, "AFTER-LAUNCH")?;
    let (nested, changed) = initial.with_nested_directories(&["src".into()])?;
    assert!(changed);
    let (selected, changed) = nested.with_selected_skill("review", None)?;
    assert!(changed);
    let text = selected.instructions();
    let positions = [
        "User instructions",
        "USER-AT-LAUNCH",
        "Project instructions",
        "ROOT-PROMPT",
        "LOCAL-PROMPT",
        "CHECK-BODY",
    ]
    .map(|marker| text.find(marker).unwrap());
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(text.matches("USER-AT-LAUNCH").count(), 1);
    assert!(!text.contains("AFTER-LAUNCH") && !text.contains("NEVER-IMPORTED"));
    assert!(text.contains("@unrelated.md"));
    let next = capture(&project, Some(&user));
    assert!(next.instructions().contains("AFTER-LAUNCH"));
    assert_eq!(
        next.manifest().full_digest(),
        before.manifest().full_digest()
    );
    fs::remove_file(standing)?;
    assert_eq!(
        capture(&project, Some(&user)).instructions(),
        before.instructions()
    );
    fs::write(project.join("AGENTS.md"), "NEW-ROOT")?;
    assert_ne!(
        capture(&project, Some(&user)).manifest().full_digest(),
        before.manifest().full_digest()
    );
    Ok(())
}

#[test]
fn user_file_limits_omit_whole_input_and_leave_the_project_budget_intact() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let user = root.path().join("personal");
    let project = root.path().join("checkout");
    write(project.join("AGENTS.md"), "REVIEWED");
    let standing = user.join("AGENTS.md");
    let before = capture(&project, None);
    write(&standing, vec![b'x'; 256 * 1024]);
    let limit = capture(&project, Some(&user));
    assert!(limit.instruction_notices().is_empty());
    assert!(limit.instructions().contains(&"x".repeat(256 * 1024)));
    for bytes in [vec![b'y'; 256 * 1024 + 1], vec![0xff]] {
        fs::write(&standing, bytes)?;
        let omitted = capture(&project, Some(&user));
        assert_eq!(omitted.instructions(), before.instructions());
        assert_eq!(
            omitted.manifest().full_digest(),
            before.manifest().full_digest()
        );
        assert_eq!(omitted.instruction_notices().len(), 1);
        assert!(omitted.instruction_notices()[0].contains("user AGENTS.md"));
    }
    Ok(())
}

#[test]
fn user_prompt_locations_do_not_gain_authority_inside_a_workspace() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    for checkout in ["ordinary", "home/.config", "other/PROJECT"] {
        let project = root.path().join(checkout);
        let user = project.join("personal");
        write(user.join("AGENTS.md"), "REPOSITORY-BYTES");
        write(user.join("commands/explain.md"), "REPOSITORY-COMMAND");
        write(
            user.join("skills/review/SKILL.md"),
            "---\nname: review\ndescription: Read changes\n---\ncontent\n",
        );
        let snapshot = capture(&project, Some(&user));
        assert!(
            snapshot
                .instruction_notices()
                .iter()
                .any(|n| n.contains("skills and commands"))
        );
        assert!(!snapshot.instructions().contains("REPOSITORY-BYTES"));
        assert_eq!(snapshot.prompt_catalog().skills().count(), 0);
        assert_eq!(snapshot.prompt_catalog().commands().count(), 0);
        let (nested, changed) = snapshot.with_nested_directories(&["personal".into()])?;
        assert!(changed);
        assert!(nested.instructions().contains("REPOSITORY-BYTES"));
        assert!(!nested.instructions().contains("User instructions"));
        assert_eq!(nested.instruction_notices(), snapshot.instruction_notices());
    }
    Ok(())
}

#[test]
fn standing_file_is_captured_once_across_workspaces_and_rechecked_for_overlap() -> anyhow::Result<()>
{
    use kuru_core::UserPrompts;
    use kuru_platform::fs::DirectoryExclusion;
    use std::sync::Arc;
    let root = tempfile::tempdir()?;
    let first = root.path().join("first");
    let second = root.path().join("second");
    let user = root.path().join("mine");
    fs::create_dir(&first)?;
    fs::create_dir(&second)?;
    write(user.join("AGENTS.md"), "STABLE-FILE");
    let launch = UserPrompts::new(&user);
    let capture = |workspace: &Path, source: &UserPrompts| {
        ConfigSnapshot::parse_for_launch(
            None,
            Some(source),
            workspace,
            None,
            None,
            None,
            &[],
            Default::default(),
            Arc::new(DirectoryExclusion::new(&root.path().join("state"))?),
        )
    };
    let original = capture(&first, &launch)?;
    assert!(original.manifest().claims().is_empty());
    assert!(original.instructions().contains("STABLE-FILE"));
    fs::write(user.join("AGENTS.md"), "NEW-FILE")?;
    assert_eq!(
        capture(&second, &launch)?.instructions(),
        original.instructions()
    );
    let overlapping = capture(root.path(), &launch)?;
    assert!(overlapping.instructions().is_empty());
    assert!(!overlapping.instruction_notices().is_empty());
    write(root.path().join("state/AGENTS.md"), "PRIVATE-FILE");
    let private = capture(&first, &UserPrompts::new(&root.path().join("state")))?;
    assert!(private.instructions().is_empty());
    assert!(!private.instruction_notices().is_empty());
    Ok(())
}

#[test]
fn a_linked_user_directory_keeps_only_independent_guidance() -> anyhow::Result<()> {
    #[cfg(unix)]
    use std::os::unix::fs::symlink;
    #[cfg(windows)]
    use std::os::windows::fs::symlink_dir as symlink;
    let root = tempfile::tempdir()?;
    let project = root.path().join("repo");
    let external = root.path().join("mine");
    let inside = project.join("nested");
    let linked = root.path().join("link");
    write(external.join("AGENTS.md"), "MY-GUIDANCE");
    write(inside.join("AGENTS.md"), "UNREVIEWED");
    symlink(&external, &linked)?;
    assert!(
        capture(&project, Some(&linked))
            .instructions()
            .contains("MY-GUIDANCE")
    );
    let untrusted = root.path().join("untrusted");
    symlink(inside, &untrusted)?;
    let rejected = capture(&project, Some(&untrusted));
    assert!(!rejected.instructions().contains("UNREVIEWED"));
    assert!(!rejected.instruction_notices().is_empty());
    let local = project.join("local");
    symlink(external, &local)?;
    assert!(
        !capture(&project, Some(&local))
            .instructions()
            .contains("MY-GUIDANCE")
    );
    Ok(())
}

#[test]
fn only_the_independent_user_file_can_follow_a_checked_link() -> anyhow::Result<()> {
    #[cfg(unix)]
    use std::os::unix::fs::symlink;
    #[cfg(windows)]
    use std::os::windows::fs::symlink_file as symlink;
    let root = tempfile::tempdir()?;
    let project = root.path().join("repo");
    let user = root.path().join("mine");
    fs::create_dir(&project)?;
    fs::create_dir(&user)?;
    let source = user.join("AGENTS.md");
    let external = root.path().join("shared.md");
    write(&external, "SHARED-GUIDANCE");
    symlink(&external, &source)?;
    let linked = capture(&project, Some(&user));
    assert!(linked.instructions().contains("SHARED-GUIDANCE"));
    assert!(linked.manifest().claims().is_empty());
    for target in [
        project.join("injected.md"),
        root.path().join("state/secret.md"),
    ] {
        fs::remove_file(&source)?;
        write(&target, "UNREVIEWED");
        symlink(target, &source)?;
        let current = ConfigSnapshot::parse_with_sources_excluding(
            None,
            Some(&user),
            &project,
            None,
            None,
            None,
            &[],
            Default::default(),
            std::sync::Arc::new(kuru_platform::fs::DirectoryExclusion::new(
                &root.path().join("state"),
            )?),
        )?;
        assert!(!current.instructions().contains("UNREVIEWED"));
        assert_eq!(current.instruction_notices().len(), 1);
    }
    fs::remove_file(&source)?;
    fs::hard_link(project.join("injected.md"), &source)?;
    let aliased = capture(&project, Some(&user));
    assert!(!aliased.instructions().contains("UNREVIEWED"));
    assert_eq!(aliased.instruction_notices().len(), 1);
    symlink(external, project.join("AGENTS.md"))?;
    assert!(ConfigSnapshot::parse(None, &project, None, Default::default()).is_err());
    Ok(())
}
