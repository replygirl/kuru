//! Exercise only the ordinary binary and the same snapshot the host uses.
use super::Sandbox;
use kuru_core::{
    ConfigSnapshot, UserPrompts,
    extensions::{DIRECTORY, FILENAME, INVENTORY, MAX_BYTES, Package},
};
use kuru_platform::fs::{Directory, DirectoryExclusion, NameRetention, Privacy, seal_private};
use std::{fs, path::PathBuf, sync::Arc};

const SAMPLE: &str = include_str!("../../samples/field-notes/kuru-package.toml");
const NAME: &str = "field-notes";

fn root(env: &Sandbox) -> PathBuf {
    env.root.path().join("config/kuru")
}

fn capture(env: &Sandbox) -> ConfigSnapshot {
    capture_with(env, &["/help"])
}

fn capture_with(env: &Sandbox, built_ins: &[&str]) -> ConfigSnapshot {
    let user = root(env);
    ConfigSnapshot::parse_for_launch(
        Some(&user.join("config.toml")),
        Some(&UserPrompts::new(&user)),
        &env.project,
        None,
        None,
        None,
        built_ins,
        Default::default(),
        Arc::new(DirectoryExclusion::new(&env.data).unwrap()),
    )
    .unwrap()
}

fn rejected(env: &Sandbox, args: &[&str], expected: &str) -> String {
    let output = env.run(args);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && error.contains(expected),
        "{args:?}: {error}"
    );
    String::from_utf8(output.stdout).unwrap()
}

fn digest(text: &str) -> &str {
    text.lines()
        .find_map(|l| l.trim().strip_prefix("SHA-256 "))
        .filter(|s| s.len() == 64)
        .expect("review should include the exact digest")
}

#[test]
fn checked_install_captures_only_the_reviewed_bytes_and_the_normal_catalog_limits() {
    let env = Sandbox::fresh_cache();
    let source = env.project.to_str().unwrap();
    let file = env.project.join(FILENAME);
    fs::write(&file, SAMPLE).unwrap();
    let config = root(&env).join("config.toml");
    let body = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        format!(
            "{body}\n[[permissions]]\naction='deny'\nselector={{kind='native',name='file_write'}}\n"
        ),
    )
    .unwrap();
    let prior = capture(&env).finalize(&Default::default()).unwrap();
    assert_eq!(prior.permissions.len(), 1);
    let review = rejected(&env, &["package", "install", source], "--approve");
    for item in [
        "skill observation",
        "command contrast",
        "mode field",
        "theme camp",
        "user authority",
    ] {
        assert!(review.contains(item), "{review}");
    }
    assert!(env.success(&["package", "list"]).is_empty());
    let sha = digest(&review);
    rejected(
        &env,
        &["package", "install", source, "--approve", "stale"],
        "approved SHA-256",
    );
    let install = ["package", "install", source, "--approve", sha];
    assert!(env.success(&install).contains("Enabled field-notes"));
    rejected(&env, &install, "already installed");
    assert!(
        env.success(&["--profile", "river", "package", "list"])
            .is_empty()
    );
    assert_eq!(digest(&env.success(&["package", "inspect", NAME])), sha);
    assert!(!env.data.exists());
    fs::write(
        &file,
        SAMPLE.replace("version = \"1.0.0\"", "version = \"1.1.0\""),
    )
    .unwrap();
    let snapshot = capture(&env);
    let catalog = snapshot.prompt_catalog();
    assert!(catalog.skills().any(|s| s.name == "observation"));
    assert!(
        catalog
            .commands()
            .any(|c| c.name == "contrast" && c.body.contains("strongest evidence"))
    );
    let later = capture_with(&env, &["/help", "/contrast"]);
    assert!(
        !later
            .prompt_catalog()
            .commands()
            .any(|c| c.name == "contrast")
    );
    assert!(
        later
            .prompt_catalog()
            .notices()
            .iter()
            .any(|m| m.contains("shadowed by a built-in"))
    );
    assert!(
        later
            .prompt_catalog()
            .skills()
            .any(|s| s.name == "observation")
    );
    assert!(!snapshot.instructions().contains("Quote the observation"));
    assert!(
        snapshot
            .with_selected_skill("observation", Some("references/missing.md"))
            .is_err()
    );
    let (selected, changed) = snapshot
        .with_selected_skill("observation", Some("references/format.md"))
        .unwrap();
    assert!(
        changed
            && selected.instructions().contains("Quote the observation")
            && selected.instructions().contains("Smallest next check")
    );
    selected.revalidate_selected_skill_sources().unwrap();
    let mut effective = selected.finalize(&Default::default()).unwrap();
    assert_eq!(effective.permissions, prior.permissions);
    effective.ui.select_theme("camp").unwrap();
    assert_eq!(effective.ui.base_theme().as_str(), "ember");
    assert!(env.success(&["modes", "@field"]).contains("Field notes"));
    let update = rejected(
        &env,
        &["package", "update", NAME, "--approve", sha],
        "approved SHA-256",
    );
    assert_ne!(digest(&update), sha);
    assert!(
        env.success(&["package", "list"])
            .contains("field-notes 1.0.0")
    );
    env.success(&["package", "update", NAME, "--approve", digest(&update)]);
    selected.revalidate_selected_skill_sources().unwrap();
    snapshot
        .with_selected_skill("observation", Some("references/format.md"))
        .unwrap();
    assert!(selected.instructions().contains("Quote the observation"));
    assert!(
        env.success(&["package", "list"])
            .contains("field-notes 1.1.0")
    );
    env.success(&["package", "disable", NAME]);
    assert!(
        env.success(&["package", "inspect", NAME])
            .contains("disabled")
    );
    assert!(
        !capture(&env)
            .prompt_catalog()
            .commands()
            .any(|c| c.name == "contrast")
    );
    let disabled: serde_json::Value =
        serde_json::from_str(&env.success(&["modes", "@field"])).unwrap();
    assert_eq!(disabled["available"], false);
    assert!(disabled.get("inspection").is_none());
    env.success(&["package", "update", NAME, "--approve", digest(&update)]);
    let installed = root(&env).join(DIRECTORY).join(INVENTORY);
    let mut state: serde_json::Value =
        serde_json::from_slice(&fs::read(&installed).unwrap()).unwrap();
    state["packages"][0]["document"] = SAMPLE.into();
    // Published records are sealed. Simulate replacing a record with a
    // different, equally private object, without relaxing its permissions.
    {
        use std::io::Write;
        let dir = Directory::open(
            &root(&env).join(DIRECTORY),
            Privacy::OwnerOnly,
            NameRetention::Movable,
        )
        .unwrap();
        let name = INVENTORY.as_ref();
        let previous = dir.read(name).unwrap();
        dir.remove_file(name, previous).unwrap();
        let mut replacement = dir.create_new(name).unwrap();
        replacement
            .write_all(&serde_json::to_vec(&state).unwrap())
            .unwrap();
        seal_private(&replacement, false).unwrap();
    }
    assert!(
        env.success(&["package", "inspect", NAME])
            .contains("changed")
    );
    let changed = capture(&env);
    assert!(
        changed
            .prompt_catalog()
            .notices()
            .iter()
            .any(|n| n.contains(NAME))
    );
    assert!(
        !changed
            .prompt_catalog()
            .skills()
            .any(|s| s.name == "observation")
    );
    env.success(&["package", "remove", NAME]);
    assert!(env.success(&["package", "list"]).is_empty());
    assert!(file.exists());
    rejected(&env, &["package", "remove", NAME], "not installed");
}

#[test]
fn precedence_refusal_and_private_storage_survive_a_second_package() {
    let env = Sandbox::fresh_cache();
    let source = env.project.to_str().unwrap();
    let file = env.project.join(FILENAME);
    fs::write(&file, SAMPLE).unwrap();
    let review = rejected(&env, &["package", "install", source], "--approve");
    env.success(&["package", "install", source, "--approve", digest(&review)]);
    let other = SAMPLE.replace("field-notes", "another");
    fs::write(&file, &other).unwrap();
    let review = rejected(&env, &["package", "install", source], "--approve");
    rejected(
        &env,
        &["package", "install", source, "--approve", digest(&review)],
        "overlaps installed package",
    );
    rejected(
        &env,
        &["package", "update", NAME],
        "must keep the package name",
    );
    assert_eq!(
        env.success(&["package", "list"]).matches("enabled").count(),
        1
    );
    let skill = env.project.join(".agents/skills/observation");
    fs::create_dir_all(&skill).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "---\nname: observation\ndescription: Project choice\n---\nProject-specific notes",
    )
    .unwrap();
    let command = root(&env).join("commands");
    fs::create_dir_all(&command).unwrap();
    fs::write(
        command.join("contrast.md"),
        "---\nname: contrast\ndescription: Personal choice\n---\nMy prompt",
    )
    .unwrap();
    let snapshot = capture(&env);
    let catalog = snapshot.prompt_catalog();
    assert_eq!(
        catalog
            .skills()
            .filter(|s| s.name == "observation")
            .map(|s| s.description.as_str())
            .collect::<Vec<_>>(),
        ["Project choice"]
    );
    assert_eq!(
        catalog
            .commands()
            .find(|c| c.name == "contrast")
            .unwrap()
            .body,
        "My prompt"
    );
    fs::create_dir_all(env.project.join(".kuru")).unwrap();
    fs::write(env.project.join(".kuru/config.toml"), "not valid toml").unwrap();
    env.success(&["package", "remove", NAME]);
    assert!(!env.data.exists());
    fs::create_dir_all(&env.data).unwrap();
    fs::write(env.data.join(FILENAME), SAMPLE).unwrap();
    rejected(
        &env,
        &["package", "install", env.data.to_str().unwrap()],
        "overlaps private state",
    );
    let linked = env.project.join("second.toml");
    fs::hard_link(&file, linked).unwrap();
    assert!(!env.run(&["package", "install", source]).status.success());
    assert!(env.success(&["package", "list"]).is_empty());
}

#[test]
fn directory_and_archive_install_review_only_the_selected_document() {
    use kuru_core::extensions::COLLECTION;
    let env = Sandbox::fresh_cache();
    let source = env.project.to_str().unwrap();
    let member = env.project.join(NAME);
    fs::create_dir(&member).unwrap();
    fs::write(member.join(FILENAME), SAMPLE).unwrap();
    let index = "format='1.0.0'\npackages=['field-notes', 'another']\n";
    fs::write(env.project.join(COLLECTION), index).unwrap();
    let review = rejected(
        &env,
        &["package", "install", member.to_str().unwrap()],
        "--approve",
    );
    let sha = digest(&review);
    assert!(
        rejected(
            &env,
            &["package", "install", source],
            "--select NAME from field-notes, another"
        )
        .is_empty()
    );
    rejected(
        &env,
        &["package", "install", source, "--select", "absent"],
        "absent from",
    );
    rejected(
        &env,
        &["package", "install", source, "--select", "another"],
        "could not open collection member",
    );
    let chosen = rejected(
        &env,
        &["package", "install", source, "--select", NAME],
        "--approve",
    );
    assert_eq!(digest(&chosen), sha);
    fs::write(env.project.join(FILENAME), SAMPLE).unwrap();
    rejected(
        &env,
        &["package", "install", source, "--select", NAME],
        "both a package",
    );
    fs::remove_file(env.project.join(FILENAME)).unwrap();
    fs::write(
        env.project.join(COLLECTION),
        "format='1.0.0'\npackages=['field-notes']",
    )
    .unwrap();
    assert_eq!(
        digest(&rejected(
            &env,
            &["package", "install", source],
            "--approve"
        )),
        sha
    );

    let archive = env.project.join("example.tar.gz");
    let file = archive.to_str().unwrap();
    let pack = |text: &str| {
        use flate2::{Compression, write::GzEncoder};
        let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for (name, content) in [
            ("example/kuru-collection.toml", index),
            ("example/field-notes/kuru-package.toml", text),
            ("example/another/kuru-package.toml", "no authority"),
        ] {
            let mut header = tar::Header::new_ustar();
            header.set_size(content.len() as u64);
            header.set_cksum();
            tar.append_data(&mut header, name, content.as_bytes())
                .unwrap();
        }
        fs::write(&archive, tar.into_inner().unwrap().finish().unwrap()).unwrap();
    };
    pack(SAMPLE);
    rejected(&env, &["package", "install", file], "--select");
    rejected(
        &env,
        &["package", "install", file, "--select", "another"],
        "invalid package",
    );
    env.success(&[
        "package",
        "install",
        file,
        "--select",
        NAME,
        "--approve",
        sha,
    ]);
    assert!(!env.project.join("example").exists());
    let installed = env.success(&["package", "inspect", NAME]);
    assert_eq!(digest(&installed), sha);
    assert!(installed.contains("example.tar.gz"));
    pack(&SAMPLE.replace("field-notes", "second"));
    rejected(&env, &["package", "update", NAME], "keep the package name");
    env.success(&["package", "disable", NAME]);
    let disabled = env.success(&["package", "inspect", NAME]);
    pack(&SAMPLE.replace("version = \"1.0.0\"", "version = \"1.1.0\""));
    let update = rejected(
        &env,
        &["package", "update", NAME, "--approve", sha],
        "approved SHA-256",
    );
    assert_ne!(digest(&update), sha);
    assert_eq!(env.success(&["package", "inspect", NAME]), disabled);
    env.success(&["package", "update", NAME, "--approve", digest(&update)]);
    assert!(
        env.success(&["package", "list"])
            .contains("field-notes 1.1.0")
    );
    let mut incomplete = fs::read(&archive).unwrap();
    incomplete.truncate(incomplete.len() - 8);
    fs::write(&archive, incomplete).unwrap();
    let output = rejected(
        &env,
        &["package", "update", NAME, "--approve", digest(&update)],
        "ustar",
    );
    assert!(output.is_empty());
    assert_eq!(
        digest(&env.success(&["package", "inspect", NAME])),
        digest(&update)
    );
    env.success(&["package", "update", NAME, source, "--approve", sha]);
    assert_eq!(digest(&env.success(&["package", "inspect", NAME])), sha);
    env.success(&["package", "remove", NAME]);

    pack(SAMPLE);
    fs::hard_link(&archive, env.project.join("alias.tar.gz")).unwrap();
    let output = rejected(
        &env,
        &[
            "package",
            "install",
            file,
            "--select",
            NAME,
            "--approve",
            sha,
        ],
        "regular file must have exactly one hardlink",
    );
    assert!(output.is_empty());
    assert!(env.success(&["package", "list"]).is_empty());
    assert!(!env.data.exists());
}

#[test]
fn collection_rejects_ambiguous_members_and_unsafe_paths() {
    use kuru_core::extensions::{INDEX_LIMIT, select_member};
    for list in [
        "",
        "'nameless', 'nameless'",
        "'../unsafe'",
        "'/root'",
        "'a/b'",
        "'.'",
        "'..'",
        "'x\\y'",
    ] {
        let index = format!("format='1.0.0'\npackages=[{list}]");
        assert!(select_member(index.as_bytes(), None).is_err(), "{index}");
    }
    assert!(select_member(b"format='2.0.0'\npackages=['a']", None).is_err());
    assert!(select_member(&vec![b'x'; INDEX_LIMIT + 1], None).is_err());
    assert!(select_member(b"format='1.0.0'\npackages=['a']\nscript='x'", None).is_err());
    let env = Sandbox::fresh_cache();
    let file = env.project.join("package.tar.gz");
    fs::File::create(&file)
        .unwrap()
        .set_len(8 * 1024 * 1024 + 1)
        .unwrap();
    let args = ["package", "install", file.to_str().unwrap()];
    rejected(&env, &args, "exceeds size limit");
    assert!(env.success(&["package", "list"]).is_empty());
    assert!(!env.data.exists());
}

#[test]
fn invalid_content_never_enters_review() {
    for invalid in [
        "format='1.0.0'\nname='empty'\nversion='0.0.1'\n".to_owned(),
        "x".repeat(MAX_BYTES + 1),
        SAMPLE.replace("field-notes", "../field-notes"),
        SAMPLE.replace("1.0.0", "1.0"),
        SAMPLE.replacen("1.0.0", "2.0.0", 1),
        SAMPLE.replace("contrast", "help"),
        SAMPLE.replace("references/format.md", "references/../format.md"),
        SAMPLE.replace("#ffa85c", "bad"),
        SAMPLE.replace("name: observation", "name: another"),
        SAMPLE.replace("id = \"field\"", "id = \"mismatch\""),
        SAMPLE.replace("field = ", "ifs = "),
        format!("arbitrary = true\n{SAMPLE}"),
        format!("name = 'duplicate'\n{SAMPLE}"),
    ] {
        assert!(Package::prepare("fixture".to_owned(), invalid, &["/help"]).is_err());
    }
}

const PROGRAMS: &str = r#"
format="1.0.0"
name="helpers"
version="1.0.0"

[[hooks.pre_turn]]
command="first-runner"
args=["space here", "second"]

[[hooks.pre_turn]]
command="second-runner"

[mcp.notes]
command="note-index"
args=["--stdio"]
allow_tools=["lookup_*"]

[mcp.reference]
url="https://example.test/guide"
"#;

fn install(env: &Sandbox, document: &str) -> String {
    fs::write(env.project.join(FILENAME), document).unwrap();
    let candidate = Package::prepare("fixture".into(), document.into(), &[]).unwrap();
    let sha = candidate.digest();
    let review = env.success(&[
        "package",
        "install",
        env.project.to_str().unwrap(),
        "--approve",
        sha,
    ]);
    assert_eq!(digest(&review), sha);
    review
}

#[test]
fn package_programs_use_checked_definitions_and_never_fill_explicit_server_fields() {
    let env = Sandbox::fresh_cache();
    let review = install(&env, PROGRAMS);
    for item in [
        "hook pre_turn",
        "first-runner",
        r#"["space here", "second"]"#,
        "second-runner",
        "mcp notes",
        "note-index",
        "--stdio",
        "lookup_*",
        "https://example.test/guide",
        "account's authority",
        "beyond",
        "without a prompt",
        "shell and file-write",
    ] {
        assert!(review.contains(item), "{review}");
    }
    let snapshot = capture(&env);
    let active = snapshot.finalize(&Default::default()).unwrap();
    assert_eq!(active.hooks.pre_turn.len(), 2);
    assert_eq!(active.mcp["notes"].args, ["--stdio"]);
    assert_eq!(
        active.mcp["reference"].url.as_deref(),
        Some("https://example.test/guide")
    );
    assert!(active.permissions.is_empty() && !active.allow_write && !active.allow_shell);
    let lookup = kuru_core::PermissionSelector::mcp("notes", "lookup_item").unwrap();
    assert_eq!(
        active.permission_decision(&lookup, None),
        kuru_core::PermissionAction::Allow
    );

    fs::create_dir_all(env.project.join(".kuru")).unwrap();
    let project = env.project.join(".kuru/config.toml");
    fs::write(
        &project,
        r#"
hooks.pre_turn=[]
[mcp.notes]
url="https://example.test/explicit"
"#,
    )
    .unwrap();
    let user = root(&env).join("config.toml");
    let existing = fs::read_to_string(&user).unwrap();
    fs::write(
        &user,
        format!("{existing}\n[mcp.reference]\ncommand='personal-index'\n"),
    )
    .unwrap();
    let selected = capture(&env).finalize(&Default::default()).unwrap();
    assert!(selected.hooks.pre_turn.is_empty());
    let notes = &selected.mcp["notes"];
    assert_eq!(notes.url.as_deref(), Some("https://example.test/explicit"));
    assert!(notes.command.is_none() && notes.args.is_empty() && notes.allow_tools.is_empty());
    assert_eq!(
        selected.mcp["reference"].command.as_deref(),
        Some("personal-index")
    );
    assert!(selected.mcp["reference"].url.is_none());

    fs::write(&project, "").unwrap();
    fs::write(&user, format!("{existing}\n[[permissions]]\naction='ask'\nselector={{kind='mcp',alias='notes',tool='lookup_item'}}\n[[hooks.pre_tool]]\ncommand='inspect'\nmatcher={{tool='lookup_*',alias='notes'}}\n")).unwrap();
    let guarded = capture(&env).finalize(&Default::default()).unwrap();
    assert_eq!(
        guarded.permission_decision(&lookup, None),
        kuru_core::PermissionAction::Ask
    );
    env.success(&["package", "disable", "helpers"]);
    let inactive = capture(&env).finalize(&Default::default()).unwrap();
    assert!(inactive.mcp.is_empty() && inactive.hooks.pre_turn.is_empty());
    assert!(inactive.unavailable.mcp.contains_key("notes"));
    assert_eq!(
        inactive.permission_decision(&lookup, None),
        kuru_core::PermissionAction::Deny
    );
    fs::write(&user,format!("{existing}\n[[permissions]]\naction='ask'\nselector={{kind='mcp',alias='unknown-server',tool='lookup_item'}}\n")).unwrap();
    assert!(
        capture(&env)
            .finalize(&Default::default())
            .err()
            .unwrap()
            .to_string()
            .contains("unknown-server")
    );
    assert_eq!(
        snapshot.finalize(&Default::default()).unwrap().mcp,
        active.mcp
    );
    assert!(!env.data.exists());
}

#[test]
fn independently_captured_packages_survive_inventory_and_theme_directory_changes() {
    let env = Sandbox::fresh_cache();
    install(&env, SAMPLE);
    let snapshot = capture(&env);
    let (selected, _) = snapshot.with_selected_skill("observation", None).unwrap();
    install(&env, PROGRAMS);
    selected.revalidate_selected_skill_sources().unwrap();
    snapshot.with_selected_skill("observation", None).unwrap();
    let user = root(&env);
    fs::write(user.join("themes"), "not a directory").unwrap();
    let mut config = capture(&env).finalize(&Default::default()).unwrap();
    config.ui.select_theme("camp").unwrap();
    assert!(config.ui.select_theme("missing").is_err());
}

#[test]
fn merged_server_and_theme_limits_are_checked_across_packages() {
    let env = Sandbox::fresh_cache();
    let mut full = String::from("format='1.0.0'\nname='many'\nversion='1.0.0'\n");
    for i in 0..64 {
        full.push_str(&format!("[mcp.p{i}]\ncommand='server'\n"));
    }
    install(&env, &full);
    fs::write(env.project.join(FILENAME), PROGRAMS).unwrap();
    let candidate = Package::prepare("fixture".into(), PROGRAMS.into(), &[]).unwrap();
    rejected(
        &env,
        &[
            "package",
            "install",
            env.project.to_str().unwrap(),
            "--approve",
            candidate.digest(),
        ],
        "64 MCP servers",
    );
    assert!(!env.success(&["package", "list"]).contains("helpers"));

    let themes = root(&env).join("themes");
    fs::create_dir_all(&themes).unwrap();
    for i in 0..64 {
        fs::write(themes.join(format!("local{i}.toml")), "base='ember'\n").unwrap();
    }
    install(&env, SAMPLE);
    let snapshot = capture(&env);
    assert!(
        snapshot
            .prompt_catalog()
            .notices()
            .iter()
            .any(|m| m.contains("package theme"))
    );
}

#[test]
fn program_declarations_reject_implicit_authority_before_listing() {
    for invalid in [
        "[hooks]\npre_turn=[]",
        "[[hooks.unknown]]\ncommand='example'",
        "[hooks]\nmax_invocations=99",
        "[[hooks.post_tool]]\ncommand='${RUNNER}'",
        "[[hooks.post_turn]]\ncommand='runner'\nargs=[\"hidden\\rarg\"]",
        "[[hooks.pre_turn]]\ncommand='runner'\ntimeout_ms=0",
        "[mcp.index]\ncommand='runner'\nenabled=false",
        "[mcp.index]\ncommand='runner'\nenv={KEY='private'}",
        "[mcp.index]\ncommand='runner'\nargs=['${TOKEN}']",
        "[mcp.index]\ncommand='runner'\nurl='https://example.test'",
        "[mcp.index]\nurl='https://user@example.test'",
        "[mcp.index]\nurl='https://example.test/?token=secret'",
        "[mcp.index]\nurl='https://example.test'\nheader_env={Authorization='KEY'}",
        "[mcp.index]\nurl='https://example.test'\noauth={enabled=true}",
    ] {
        let text = format!("{SAMPLE}\n{invalid}");
        assert!(
            Package::prepare("fixture".into(), text, &[]).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn an_expected_package_can_be_reviewed_without_installation_and_changes_invalidate_trust() {
    let env = Sandbox::fresh_cache();
    fs::create_dir_all(env.project.join(".kuru")).unwrap();
    let config = env.project.join(".kuru/config.toml");
    let expected = Package::prepare("fixture".into(), SAMPLE.into(), &[]).unwrap();
    let sha = expected.digest();
    fs::write(&config, format!("[packages]\nfield-notes='{sha}'\n")).unwrap();
    let status = env.success(&["trust", "status"]);
    assert!(
        status.contains("field-notes") && status.contains(sha) && status.contains("missing"),
        "{status}"
    );
    rejected(&env, &["run", "hello"], "workspace authority");
    assert!(!env.data.exists());
    env.success(&["trust", "approve", "--yes"]);
    assert!(env.success(&["package", "list"]).is_empty());
    install(&env, SAMPLE);
    let installed = env.success(&["trust", "status"]);
    assert!(
        installed.contains("field-notes") && installed.contains("(enabled)"),
        "{installed}"
    );
    fs::write(
        &config,
        format!("packages.field-notes='{}'", "f".repeat(64)),
    )
    .unwrap();
    let changed = env.success(&["trust", "status"]);
    assert!(changed.contains("(missing)"), "{changed}");
    rejected(&env, &["run", "hello"], "workspace authority");
    assert_eq!(digest(&env.success(&["package", "inspect", NAME])), sha);
}

#[test]
fn direct_package_tool_commands_report_permission_required_and_denied() {
    let env = Sandbox::new();
    install(&env, PROGRAMS.split("[mcp.notes]").next().unwrap());
    let config = root(&env).join("config.toml");
    let existing = fs::read_to_string(&config).unwrap();
    let target = env.project.join("blocked.txt");
    let original = "alpha\none\n";
    fs::write(&target, original).unwrap();
    for (action, expected) in [
        ("ask", "permission_required"),
        ("deny", "permission_denied"),
    ] {
        let rules: String = ["file_read", "file_write", "file_delete"]
            .iter()
            .map(|name| format!("\n[[permissions]]\naction='{action}'\nselector={{kind='native',name='{name}'}}\n"))
            .collect();
        fs::write(&config, format!("{existing}{rules}")).unwrap();
        let path = r#"{"path":"blocked.txt"}"#;
        for (name, args) in [
            ("file_read", path),
            (
                "file_write",
                r#"{"path":"blocked.txt","content":"not approved"}"#,
            ),
            (
                "file_edit",
                r#"{"path":"blocked.txt","hunks":[{"before":"alpha\n","old":"one","after":"\n","replacement":"un"}]}"#,
            ),
            ("file_delete", path),
        ] {
            let output = env.run(&["--allow-write", "tool", name, "--args", args]);
            let error = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(3), "{action} {name}: {error}");
            assert!(output.stdout.is_empty());
            let refusal: serde_json::Value =
                serde_json::from_str(error.lines().last().unwrap()).unwrap();
            assert_eq!(refusal["tool"], name, "{error}");
            assert_eq!(refusal["error"], expected, "{error}");
            assert_eq!(fs::read_to_string(&target).unwrap(), original);
        }
    }
}
