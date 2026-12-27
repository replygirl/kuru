#![cfg(test)]

use std::{fs, path::Path};

use kuru_core::{Config, ConfigSnapshot, InvocationOverrides};
use serde_json::Value;
use tempfile::TempDir;

const SCHEMA: &str = include_str!("../../../apps/kuru-docs/public/configuration.v1.schema.json");

fn schema() -> jsonschema::Validator {
    jsonschema::validator_for(&serde_json::from_str(SCHEMA).unwrap()).unwrap()
}

fn managed_schema() -> jsonschema::Validator {
    let mut schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let properties = schema["properties"].clone();
    let provider_aliases = schema["dependentSchemas"].clone();
    schema["$defs"]["configValues"] = serde_json::json!({
        "type": "object",
        "additionalProperties": false,
        "properties": properties,
        "dependentSchemas": provider_aliases,
    });
    let root = schema.as_object_mut().unwrap();
    root.remove("properties");
    root.remove("additionalProperties");
    root.remove("type");
    root.insert("$ref".into(), "#/$defs/managed".into());
    jsonschema::validator_for(&schema).unwrap()
}

fn json_from_toml(text: &str) -> Value {
    serde_json::to_value(toml::from_str::<toml::Value>(text).unwrap()).unwrap()
}

fn parse_config(text: &str) -> anyhow::Result<Config> {
    let dir = TempDir::new().unwrap();
    write(dir.path().join(".kuru/config.toml"), text);
    Config::load(None, dir.path(), None)
}

fn write(path: impl AsRef<Path>, text: &str) {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn shell_authority_follows_layers_cli_and_managed_locks() {
    use kuru_core::ShellProfile::{ReadOnly, Unrestricted, WorkspaceWrite};

    let defaults = Config::default().shell;
    assert_eq!(defaults.profile, Unrestricted);
    assert!(!defaults.network && !defaults.profile_locked());
    assert!(defaults.description(Unrestricted).contains("private state"));
    let validator = schema();
    for text in [
        "[shell]\nprofile='typo'",
        "[shell]\nnetwork='on'",
        "[shell]\nextra=true",
        "[shell]\nwritable_directories=['a','a']",
    ] {
        assert!(!validator.is_valid(&json_from_toml(text)), "{text}");
        assert!(parse_config(text).is_err(), "{text}");
    }
    for root in ["relative", "/", "/x/../other"] {
        assert!(parse_config(&format!("[shell]\nwritable_directories=['{root}']")).is_err());
    }
    let dir = TempDir::new().unwrap();
    let project = dir.path().join("work");
    let file = project.join(".kuru/config.toml");
    let user = dir.path().join("user.toml");
    let managed = dir.path().join("managed.toml");
    write(&user, "[shell]\nprofile='workspace-write'\nnetwork=true");
    let capture = |lock: bool, shell_profile| {
        ConfigSnapshot::parse_with_layers(
            Some(&user),
            &project,
            None,
            None,
            lock.then_some(managed.as_path()),
            InvocationOverrides {
                shell_profile,
                ..Default::default()
            },
        )
    };
    let repository = |profile: kuru_core::ShellProfile, cache: &str| {
        let root = dir.path().join(cache);
        let raw = format!(
            "[shell]\nprofile='{profile}'\nwritable_directories=[{}]",
            toml::Value::String(root.to_string_lossy().into_owned()),
        );
        assert!(validator.is_valid(&json_from_toml(&raw)));
        write(&file, &raw);
        let captured = capture(false, None).unwrap();
        let manifest = captured.manifest();
        assert!(manifest.claims().iter().any(|claim| {
            let review = claim.display().as_str();
            review.contains(&format!("{root:?}")) && review.contains("network on")
        }));
        manifest.full_digest()
    };
    let first = repository(Unrestricted, "cache");
    let second = repository(ReadOnly, "cache");
    assert_ne!(first, second);
    assert_ne!(second, repository(ReadOnly, "other"));
    let lock = "[constraints.shell]\nprofile='workspace-write'";
    assert!(managed_schema().is_valid(&json_from_toml(lock)));
    write(&managed, lock);
    assert!(capture(true, Some(Unrestricted)).is_err());
    let chosen = capture(true, Some(WorkspaceWrite)).unwrap();
    let display = chosen
        .display_projection(&Default::default(), Default::default())
        .unwrap();
    assert!(
        display
            .rows
            .iter()
            .any(|row| row.path == "shell.profile" && row.source == "command line")
    );
    let shell = chosen.finalize(&Default::default()).unwrap().shell;
    assert_eq!(shell.profile, WorkspaceWrite);
    assert!(shell.network && shell.profile_locked());
    assert_eq!(shell.writable_directories, [dir.path().join("other")]);
    assert!(shell.description(WorkspaceWrite).contains("1 extra"));
}

#[test]
fn published_schema_accepts_defaults_and_documented_configuration() {
    let validator = schema();
    let defaults = serde_json::to_value(Config::default()).unwrap();
    assert!(validator.is_valid(&defaults));
    assert_eq!(Config::default().context_compaction_threshold_percent, 75);
    assert_eq!(
        Config::default().context_compaction_output_reserve_tokens,
        1_024
    );
    let example = "provider='responses'\nmodel='future-model'\neffort='future-effort'\nassumed_context_window_tokens=64000\ncontext_output_reserve_tokens=4096\ncontext_compaction_threshold_percent=80\ncontext_compaction_output_reserve_tokens=2048\n[mcp.local]\ncommand='runner'\nargs=['--stdio']\n[mcp.local.env]\nTOKEN='from-environment'\n[external_agents]\npeer='https://example.test/a2a'\n[memory]\nstartup_timeout_secs=60";
    let value = json_from_toml(example);
    assert!(validator.is_valid(&value));
    parse_config(example).unwrap();
    for threshold in [50, 95] {
        let text = format!("context_compaction_threshold_percent={threshold}");
        assert!(validator.is_valid(&json_from_toml(&text)), "schema: {text}");
        parse_config(&text).unwrap();
    }
}

#[test]
fn built_in_modes_match_the_schema_diagnostic_and_profile_keys() {
    use kuru_core::Mode;
    let validator = schema();
    let document: Value = serde_json::from_str(SCHEMA).unwrap();
    let names = &document["$defs"]["mode"];
    assert_eq!(names["default"], Mode::default().as_str());
    assert_eq!(names["anyOf"][0]["enum"], serde_json::json!(Mode::ALL));
    let diagnostic = "unknown".parse::<Mode>().unwrap_err().to_string();
    for mode in Mode::ALL {
        let text = format!("mode='{mode}'\n[codex_parts.{mode}.example]\nmodel='demo'");
        assert!(validator.is_valid(&json_from_toml(&text)), "{mode}");
        assert_eq!(parse_config(&text).unwrap().mode, mode);
        assert!(diagnostic.contains(mode.as_str()), "{diagnostic}");
        let reserved = format!("mode='@{mode}'");
        assert!(!validator.is_valid(&json_from_toml(&reserved)));
        assert!(parse_config(&reserved).is_err());
    }
}

#[test]
fn syntax_palette_roles_are_optional_and_share_the_exact_schema_and_parser_bounds() {
    let validator = schema();
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let palette = &schema["properties"]["ui"]["properties"]["palette"];
    let roles = palette["propertyNames"]["enum"].as_array().unwrap();
    assert_eq!(palette["maxProperties"], roles.len());
    let mut text = String::from("[ui.palette]\n");
    for role in roles {
        text.push_str(&format!("{} = '#5AB378'\n", role.as_str().unwrap()));
    }
    assert!(validator.is_valid(&json_from_toml(&text)));
    let parsed = parse_config(&text).unwrap();
    assert_eq!(parsed.ui.palette.len(), roles.len());
    for name in [
        "comment",
        "keyword",
        "string",
        "number",
        "type",
        "function",
        "variable",
        "operator",
        "punctuation",
    ] {
        assert_eq!(parsed.ui.palette[name], "#5AB378");
    }
    for invalid in ["keyword = '#abc'", "commentary = '#0055aa'"] {
        let text = format!("[ui.palette]\n{invalid}");
        assert!(!validator.is_valid(&json_from_toml(&text)));
        assert!(parse_config(&text).is_err());
    }
}

#[test]
fn theme_configuration_has_schema_parity_layered_leaves_and_no_authority_claim() {
    let validator = schema();
    for text in [
        "[ui]\ntheme='dark'",
        "[ui]\ntheme='light'\n[ui.palette]\naccent='#0F766E'",
        "[ui.palette]\ntext='#ffffff'",
    ] {
        let schema_valid = validator.is_valid(&json_from_toml(text));
        let native_valid = parse_config(text).is_ok();
        assert_eq!(schema_valid, native_valid, "theme parity: {text}");
    }
    for text in [
        "[ui]\nunknown=true",
        "[ui]\ntheme='../project'",
        "[ui]\ntheme=''",
        "[ui]\ntheme='Name'",
        "[ui]\ntheme='name01234567890123456789012345678901234567890123456789'",
        "[ui.palette]\nunknown='#ffffff'",
        "[ui.palette]\ntext='ffffff'",
        "[ui.palette]\ntext='#fffffff'",
    ] {
        assert!(!validator.is_valid(&json_from_toml(text)), "schema: {text}");
        assert!(parse_config(text).is_err(), "native: {text}");
    }
    let user_chosen = "[ui.palette]\ntext='#151b2a'";
    assert!(validator.is_valid(&json_from_toml(user_chosen)));
    assert!(parse_config(user_chosen).is_ok());

    let dir = TempDir::new().unwrap();
    let project = dir.path().join("project");
    fs::create_dir(&project).unwrap();
    let user = dir.path().join("user.toml");
    let local = dir.path().join("local.toml");
    write(&user, "[ui]\ntheme='light'\n[ui.palette]\naccent='#0f766e'");
    write(project.join(".kuru/config.toml"), "[ui]\ntheme='dark'");
    write(&local, "[ui.palette]\nsecondary='#c1a6f7'");
    let config = Config::load(Some(&user), &project, Some(&local)).unwrap();
    assert_eq!(config.ui.theme, kuru_core::UiThemeName::Dark);
    assert_eq!(config.ui.palette["accent"], "#0f766e");
    assert_eq!(config.ui.palette["secondary"], "#c1a6f7");

    let managed = dir.path().join("managed.toml");
    let managed_text = "[defaults.ui]\ntheme='light'\n[defaults.ui.palette]\nwarning='#c68820'";
    write(&managed, managed_text);
    assert!(managed_schema().is_valid(&json_from_toml(managed_text)));
    let effective = ConfigSnapshot::parse_with_layers(
        Some(&user),
        &project,
        None,
        Some(&local),
        Some(&managed),
        InvocationOverrides {
            typed_config: vec![
                "ui.theme='light'".into(),
                "ui.palette.error='#b91c1c'".into(),
            ],
            ..InvocationOverrides::default()
        },
    )
    .unwrap();
    let projection = effective
        .display_projection(
            &kuru_core::ProjectPreferences::default(),
            kuru_core::ConfigDisplayBounds::default(),
        )
        .unwrap();
    let theme_leaf = projection
        .rows
        .iter()
        .find(|row| row.path == "ui.theme")
        .unwrap();
    assert_eq!(theme_leaf.value, "light");
    assert_eq!(theme_leaf.source, "command line");
    let secondary_leaf = projection
        .rows
        .iter()
        .find(|row| row.path == "ui.palette.secondary")
        .unwrap();
    let expected_source = local
        .to_string_lossy()
        .chars()
        .flat_map(char::escape_default)
        .take(160)
        .collect::<String>();
    assert_eq!(secondary_leaf.source, expected_source);
    let effective = effective
        .finalize(&kuru_core::ProjectPreferences::default())
        .unwrap();
    assert_eq!(effective.ui.theme, kuru_core::UiThemeName::Light);
    assert_eq!(effective.ui.palette["warning"], "#c68820");
    assert_eq!(effective.ui.palette["accent"], "#0f766e");
    assert_eq!(effective.ui.palette["secondary"], "#c1a6f7");
    assert_eq!(effective.ui.palette["error"], "#b91c1c");

    write(&managed, "[constraints.ui]\ntheme='dark'\n");
    assert!(managed_schema().is_valid(&json_from_toml("[constraints.ui]\ntheme='dark'")));
    let constrained = ConfigSnapshot::parse_with_layers(
        Some(&user),
        &project,
        None,
        Some(&local),
        Some(&managed),
        InvocationOverrides {
            typed_config: vec!["ui.theme='light'".into()],
            ..InvocationOverrides::default()
        },
    );
    assert!(
        constrained.is_err(),
        "typed theme bypassed managed constraint"
    );

    let before = ConfigSnapshot::parse(None, &project, None, InvocationOverrides::default())
        .unwrap()
        .manifest()
        .full_digest();
    write(project.join(".kuru/config.toml"), "[ui]\ntheme='light'");
    let after = ConfigSnapshot::parse(None, &project, None, InvocationOverrides::default())
        .unwrap()
        .manifest()
        .full_digest();
    assert_eq!(before, after, "theme preference became workspace authority");
}

#[test]
fn plain_is_captured_from_the_personal_file_alone() {
    let validator = schema();
    let dir = TempDir::new().unwrap();
    let project = dir.path().join("project");
    let shared = project.join(".kuru/config.toml");
    let discovered = project.join(".kuru/config.local.toml");
    let user = dir.path().join("home/config.toml");
    let explicit = dir.path().join("explicit.toml");
    let managed = dir.path().join("managed.toml");
    let read = |other: &str, typed_config| {
        ConfigSnapshot::parse_with_layers(
            Some(&user),
            &project,
            Some((&discovered, other)),
            Some(&explicit),
            Some(&managed),
            InvocationOverrides {
                typed_config,
                ..InvocationOverrides::default()
            },
        )
    };
    for chosen in [true, false] {
        let personal = format!("[ui]\nplain={chosen}");
        let other = format!("[ui]\nplain={}", !chosen);
        assert!(validator.is_valid(&json_from_toml(&personal)));
        write(&user, &personal);
        write(&shared, &other);
        write(&explicit, &other);
        write(
            &managed,
            &format!(
                "[defaults.ui]\nplain={}\n[constraints.ui]\nplain={}",
                !chosen, !chosen
            ),
        );
        let snapshot = read(&other, vec!["ui.theme='light'".into()]).unwrap();
        write(&user, &other);
        assert_eq!(snapshot.personal_plain(), chosen);
        let ui = snapshot.finalize(&Default::default()).unwrap().ui;
        assert_eq!(ui.plain, chosen);
        assert_eq!(ui.theme, kuru_core::UiThemeName::Light);
        for assignment in ["ui.plain=true", "ui={plain=false}"] {
            assert!(
                read(&other, vec![assignment.into()])
                    .unwrap_err()
                    .to_string()
                    .contains("--plain")
            );
        }
    }
    assert!(!parse_config("[ui]\nplain=true").unwrap().ui.plain);
    for malformed in ["ui.plain='yes'", "ui.plain=1", "ui.plain={}"] {
        assert!(!validator.is_valid(&json_from_toml(malformed)));
        assert!(parse_config(malformed).is_err());
        write(&user, malformed);
        assert!(read("", vec![]).is_err());
    }
}

#[test]
fn notification_preferences_match_the_schema_and_layering() {
    use kuru_core::UiNotifications::{Bell, Desktop, Off};
    let validator = schema();
    let ui = &serde_json::from_str::<Value>(SCHEMA).unwrap()["properties"]["ui"];
    assert_eq!(ui["default"]["notifications"], "desktop");
    assert_eq!(ui["properties"]["notifications"]["default"], "desktop");
    assert_eq!(parse_config("").unwrap().ui.notifications, Desktop);
    for (value, preference) in [("desktop", Desktop), ("bell", Bell), ("off", Off)] {
        let text = format!("[ui]\nnotifications='{value}'");
        assert!(validator.is_valid(&json_from_toml(&text)));
        assert_eq!(parse_config(&text).unwrap().ui.notifications, preference);
    }
    for value in ["true", "0", "'quiet'", "'Bell'"] {
        let text = format!("[ui]\nnotifications={value}");
        assert!(!validator.is_valid(&json_from_toml(&text)));
        assert!(parse_config(&text).is_err());
    }
    let dir = TempDir::new().unwrap();
    let user = dir.path().join("user.toml");
    let managed = dir.path().join("managed.toml");
    write(&user, "[ui]\nnotifications='off'");
    let constraints = "[constraints.ui]\nnotifications='bell'";
    write(&managed, constraints);
    assert!(managed_schema().is_valid(&json_from_toml(constraints)));
    let effective = |policy: Option<&Path>| {
        ConfigSnapshot::parse_with_layers(
            Some(&user),
            dir.path(),
            None,
            None,
            policy,
            InvocationOverrides {
                typed_config: vec!["ui.notifications='desktop'".into()],
                ..InvocationOverrides::default()
            },
        )
        .and_then(|snapshot| snapshot.finalize(&Default::default()))
        .map(|config| config.ui.notifications)
    };
    assert_eq!(effective(None).unwrap(), Desktop);
    assert!(effective(Some(&managed)).is_err());
}

#[test]
fn theme_selector_schema_matches_every_builtin_and_checked_name() {
    let validator = schema();
    let document: Value = serde_json::from_str(SCHEMA).unwrap();
    let names = &document["properties"]["ui"]["properties"]["theme"]["anyOf"][0]["enum"];
    assert_eq!(names, &serde_json::json!(kuru_core::UiThemeName::BUILTINS));
    for name in kuru_core::UiThemeName::BUILTINS {
        let text = format!("[ui]\ntheme='{}'", name.as_str());
        assert!(validator.is_valid(&json_from_toml(&text)));
        assert_eq!(parse_config(&text).unwrap().ui.theme, name);
    }
    let missing = "[ui]\ntheme='ocean-blue_2'";
    assert!(validator.is_valid(&json_from_toml(missing)));
    assert!(
        parse_config(missing)
            .unwrap_err()
            .to_string()
            .contains("themes/ocean-blue_2.toml")
    );
}

#[test]
fn user_themes_are_captured_once_with_inline_overrides_and_managed_locks() {
    let root = TempDir::new().unwrap();
    let project = root.path().join("project");
    fs::create_dir(&project).unwrap();
    let user = root.path().join("authored/config.toml");
    let file = root.path().join("authored/themes/ocean-blue_2.toml");
    let managed = root.path().join("managed.toml");
    write(
        &user,
        "[ui]\ntheme='ocean-blue_2'\n[ui.palette]\naccent='#ab37ab'",
    );
    write(
        &file,
        "base='high-contrast-light'\n[palette]\naccent='#ab3581'\nstring='#063361'",
    );
    write(file.with_file_name("dark.toml"), "base='light'");
    write(
        file.with_file_name("other.toml"),
        "[palette]\nmuted='#123456'",
    );
    write(file.with_file_name("Bad.Name.toml"), "base='light'");
    let snapshot = ConfigSnapshot::parse(Some(&user), &project, None, Default::default()).unwrap();
    let projection = snapshot
        .display_projection(&Default::default(), Default::default())
        .unwrap();
    let leaf = projection
        .rows
        .iter()
        .find(|row| row.path == "ui.theme")
        .unwrap();
    assert_eq!(leaf.value, "ocean-blue_2");
    assert!(leaf.source.ends_with("config.toml"));
    write(&file, "base='ember'");
    let mut ui = snapshot.finalize(&Default::default()).unwrap().ui;
    let inline = toml::to_string(&ui).unwrap();
    assert!(inline.contains("ocean-blue_2"));
    assert!(!inline.contains("063361") && !inline.contains("other"));
    assert_eq!(ui.base_theme().as_str(), "high-contrast-light");
    assert_eq!(ui.color_override("accent"), Some("#ab37ab"));
    assert_eq!(ui.color_override("string"), Some("#063361"));
    assert_eq!(
        ui.theme_names().collect::<Vec<_>>(),
        vec![
            "dark",
            "light",
            "high-contrast-dark",
            "high-contrast-light",
            "ember",
            "auto",
            "ocean-blue_2",
            "other"
        ]
    );
    ui.select_theme("dark").unwrap();
    assert_eq!(ui.base_theme().as_str(), "dark");
    assert_eq!(ui.color_override("string"), None);
    ui.select_theme("other").unwrap();
    assert_eq!(ui.base_theme().as_str(), "dark");
    assert_eq!(ui.color_override("muted"), Some("#123456"));
    ui.select_theme("ocean-blue_2").unwrap();
    assert_eq!(ui.base_theme().as_str(), "high-contrast-light");

    write(&managed, "[constraints.ui]\ntheme='ocean-blue_2'");
    let mut ui = ConfigSnapshot::parse_with_layers(
        Some(&user),
        &project,
        None,
        None,
        Some(&managed),
        Default::default(),
    )
    .unwrap()
    .finalize(&Default::default())
    .unwrap()
    .ui;
    assert!(ui.theme_locked());
    assert!(ui.select_theme("light").is_err());
    assert_eq!(ui.base_theme().as_str(), "ember");
}

#[test]
fn invalid_theme_entries_identify_the_failure_without_revealing_unrelated_values() {
    let root = TempDir::new().unwrap();
    let project = root.path().join("project");
    fs::create_dir(&project).unwrap();
    let user = root.path().join("user.toml");
    let themes = root.path().join("themes");
    write(&user, "");
    for (name, body) in [
        ("syntax", "base = '\nsecret = 'private-value'"),
        ("field", "other = 'private-value'"),
        ("cyclic", "base = 'cyclic'"),
        ("dynamic", "base = 'auto'"),
        ("unknown", "[palette]\nnot_a_role = 'private-value'"),
        ("invalid", "[palette]\ntext = 'private-value'"),
    ] {
        write(themes.join(format!("{name}.toml")), body);
    }
    write(themes.join("large.toml"), &" ".repeat(16 * 1024 + 1));
    write(themes.join("limit.toml"), &" ".repeat(16 * 1024));
    fs::create_dir(themes.join("directory.toml")).unwrap();
    fs::write(themes.join("binary.toml"), [0xff]).unwrap();
    let mut ui = Config::load(Some(&user), &project, None).unwrap().ui;
    ui.select_theme("limit").unwrap();
    for (name, diagnostic) in [
        ("syntax", "line"),
        ("field", "line"),
        ("cyclic", "base"),
        ("dynamic", "base"),
        ("unknown", "not_a_role"),
        ("invalid", "palette.text"),
        ("directory", "open"),
        ("binary", "UTF-8"),
        ("large", "16384"),
    ] {
        let error = ui.select_theme(name).unwrap_err().to_string();
        assert!(
            error.contains(&format!("themes/{name}.toml")) && error.contains(diagnostic),
            "{error}"
        );
        assert!(!error.contains("private-value") && error.len() < 256);
        assert_eq!(ui.theme.as_str(), "limit");
    }
    for i in 0..55 {
        write(themes.join(format!("extra{i}.toml")), "");
    }
    let mut ui = Config::load(Some(&user), &project, None).unwrap().ui;
    ui.select_theme("ember").unwrap();
    let error = ui.select_theme("limit").unwrap_err().to_string();
    assert!(error.contains("64 entries"), "{error}");
}

#[test]
fn user_theme_discovery_excludes_workspace_private_and_linked_sources() {
    use std::sync::Arc;
    let root = TempDir::new().unwrap();
    let project = root.path().join("project");
    let user = root.path().join("user");
    let private = root.path().join("state");
    let workspace_file = project.join("themes/untrusted.toml");
    write(&workspace_file, "[palette]\nworkspace_secret='theme'");
    write(
        private.join("themes/untrusted.toml"),
        "[palette]\nprivate_secret='theme'",
    );
    fs::create_dir_all(user.join("themes")).unwrap();
    fs::hard_link(&workspace_file, user.join("themes/linked.toml")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&workspace_file, user.join("themes/alias.toml")).unwrap();
    for root in [&project, &private, &user] {
        let exclusion = Arc::new(kuru_platform::fs::DirectoryExclusion::new(&private).unwrap());
        let mut ui = ConfigSnapshot::parse_with_sources_excluding(
            None,
            Some(root),
            &project,
            None,
            None,
            None,
            &[],
            Default::default(),
            exclusion,
        )
        .unwrap()
        .finalize(&Default::default())
        .unwrap()
        .ui;
        for name in ["untrusted", "linked", "alias"] {
            let error = ui.select_theme(name).unwrap_err().to_string();
            assert!(
                error.contains("unknown ui.theme") || error.contains("safely open"),
                "{error}"
            );
            assert!(!error.contains("secret"));
        }
    }
}

#[test]
fn lifecycle_hook_schema_matches_native_parser_and_bounds() {
    let validator = schema();
    let published: Value = serde_json::from_str(SCHEMA).unwrap();
    let hooks = &published["properties"]["hooks"]["default"];
    assert_eq!(
        *hooks,
        serde_json::to_value(Config::default().hooks).unwrap()
    );
    for (section, field) in [("hooks", "max_total_ms"), ("hookCommand", "timeout_ms")] {
        let property = &published["$defs"][section]["properties"][field];
        assert_eq!(property["type"], "integer");
        assert!(property.get("default").is_none());
    }
    let explicit =
        "[hooks]\nmax_total_ms=120000\n[[hooks.pre_turn]]\ncommand='test'\ntimeout_ms=5000";
    assert!(validator.is_valid(&json_from_toml(explicit)));
    let hooks = parse_config(explicit).unwrap().hooks;
    assert_eq!(hooks.max_total_ms, Some(120_000));
    assert_eq!(hooks.pre_turn[0].timeout_ms, Some(5_000));
    for (text, accepted) in [
        (
            "[[hooks.pre_turn]]\ncommand='turn-policy'\nargs=['--strict']\ntimeout_ms=5000\nmax_output_bytes=65536\n[[hooks.post_tool]]\ncommand='tool-observer'",
            true,
        ),
        ("[hooks]\nunknown=[]", false),
        ("[[hooks.pre_turn]]\ncommand=''", false),
        ("[[hooks.pre_turn]]\ncommand='policy'\ntimeout_ms=0", false),
        (
            "[[hooks.pre_turn]]\ncommand='policy'\ntimeout_ms=120001",
            false,
        ),
        (
            "[[hooks.pre_turn]]\ncommand='policy'\nmax_output_bytes=262145",
            false,
        ),
        ("[hooks]\nmax_invocations=0", false),
        ("[hooks]\nmax_total_ms=600001", false),
        ("[hooks]\nmax_total_ms=0", false),
        ("[hooks]\nmax_annotation_bytes=1048577", false),
        ("[[hooks.pre_turn]]\ncommand='policy'\nunknown=true", false),
        (
            "[[hooks.pre_tool]]\ncommand='policy'\nmatcher={tool='file_*'}",
            true,
        ),
        (
            "[mcp.repo]\ncommand='runner'\n[[hooks.post_tool]]\ncommand='observe'\nmatcher={alias='repo',tool='lookup?'}",
            true,
        ),
        (
            "[[hooks.pre_turn]]\ncommand='policy'\nmatcher={tool='*'}",
            false,
        ),
        (
            "[[hooks.post_turn]]\ncommand='policy'\nmatcher={tool='*'}",
            false,
        ),
        (
            "[[hooks.speaker_selected]]\ncommand='policy'\nmatcher={tool='*'}",
            false,
        ),
    ] {
        assert_eq!(
            validator.is_valid(&json_from_toml(text)),
            accepted,
            "schema: {text}"
        );
        assert_eq!(parse_config(text).is_ok(), accepted, "native: {text}");
    }

    let too_many = (0..17)
        .map(|_| "[[hooks.pre_tool]]\ncommand='policy'")
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!validator.is_valid(&json_from_toml(&too_many)));
    assert!(parse_config(&too_many).is_err());

    for invalid in [
        "'file_read'",
        "['file_read', 'repo']",
        "{}",
        "{tool=''}",
        "{tool='   '}",
        "{tool='read[xy]'}",
        "{tool='read{a,b}'}",
        "{tool=\"read\\nline\"}",
        "{tool='*',alias='repo*'}",
        "{tool='file_*',path='src'}",
        &format!("{{tool='{}'}}", "a".repeat(257)),
    ] {
        let text = format!(
            "[mcp.repo]\ncommand='runner'\n[[hooks.post_tool]]\ncommand='observe'\nmatcher={invalid}"
        );
        assert!(
            !validator.is_valid(&json_from_toml(&text)),
            "schema: {text}"
        );
        assert!(parse_config(&text).is_err(), "native: {text}");
    }
}

#[test]
fn managed_schema_and_native_parser_accept_typed_locks_and_reject_unknown_keys() {
    let validator = managed_schema();
    let dir = TempDir::new().unwrap();
    let project = dir.path().join("project");
    fs::create_dir(&project).unwrap();
    let managed = dir.path().join("managed.toml");
    for (text, accepted) in [
        (
            "[defaults]\nmax_rounds=4\n[constraints]\nallow_shell=false\nmax_tool_calls=12\npermissions=[]",
            true,
        ),
        ("[constraints]\nunknown_rule=true", false),
        ("[constraints]\nmax_tool_calls='wrong'", false),
        ("[defaults.memory]\nstartup_timeout_secs=0", false),
        ("[defaults.memory]\nseal_new=true", false),
        ("[constraints.memory]\nseal_new=false", false),
    ] {
        write(&managed, text);
        let valid_schema = validator.is_valid(&json_from_toml(text));
        let valid_native = ConfigSnapshot::parse_with_layers(
            None,
            &project,
            None,
            None,
            Some(&managed),
            InvocationOverrides::default(),
        )
        .is_ok();
        assert_eq!(valid_schema, accepted, "schema: {text}");
        assert_eq!(valid_native, accepted, "native: {text}");
    }
}

#[test]
fn schema_and_parser_reject_unknown_keys_and_shared_bounds() {
    let validator = schema();
    for text in [
        "unexpected=true",
        "[memory]\nunexpected=true",
        "[mcp.local]\ncommand='runner'\nunexpected=true",
        "assumed_context_window_tokens=0",
        "assumed_context_window_tokens=2000001",
        "context_output_reserve_tokens=0",
        "context_output_reserve_tokens=2000001",
        "context_compaction_threshold_percent=49",
        "context_compaction_threshold_percent=96",
        "context_compaction_output_reserve_tokens=0",
        "context_compaction_output_reserve_tokens=2000001",
        "[memory]\nstartup_timeout_secs=0",
        "[memory]\nservice_idle_timeout_secs=301",
        "[memory]\nservice_idle_timeout_secs=-1",
        "[memory]\nservice_idle_timeout_secs=1.5",
    ] {
        assert!(!validator.is_valid(&json_from_toml(text)), "schema: {text}");
        assert!(parse_config(text).is_err(), "parser: {text}");
    }

    let too_many_mcp = (0..65)
        .map(|index| format!("[mcp.m{index}]\ncommand='runner'"))
        .collect::<Vec<_>>()
        .join("\n");
    let too_many_agents = format!(
        "[external_agents]\n{}",
        (0..65)
            .map(|index| format!("a{index}='https://example.test/a2a'"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    for text in [too_many_mcp, too_many_agents] {
        assert!(
            !validator.is_valid(&json_from_toml(&text)),
            "schema: {text}"
        );
        assert!(parse_config(&text).is_err(), "parser: {text}");
    }
}

#[test]
fn only_the_user_can_choose_protection_for_new_stores() {
    let dir = TempDir::new().unwrap();
    let user = dir.path().join("user.toml");
    let project = dir.path().join("project");
    fs::create_dir(&project).unwrap();
    let validator = schema();
    assert!(!Config::default().memory.seal_new);
    assert!(!validator.is_valid(&json_from_toml("memory.seal_new='true'")));
    let explicit = project.join("explicit.toml");
    for enabled in [true, false] {
        let text = format!("memory.seal_new={enabled}");
        assert!(validator.is_valid(&json_from_toml(&text)));
        write(&user, &text);
        let settings = Config::load_memory(Some(&user), &project, None).unwrap();
        assert_eq!(settings.seal_new, enabled);

        let override_text = format!("memory.seal_new={}", !enabled);
        write(&explicit, &override_text);
        let parse = |discovered, local, typed_config| {
            ConfigSnapshot::parse_with_layers(
                Some(&user),
                &project,
                discovered,
                local,
                None,
                InvocationOverrides {
                    typed_config,
                    ..Default::default()
                },
            )
        };
        assert!(parse(None, Some(&explicit), vec![]).is_err());
        assert!(parse(Some((&explicit, &override_text)), None, vec![]).is_err());
        assert!(parse(None, None, vec![override_text.clone()]).is_err());
        assert!(parse(None, None, vec!["memory={seal_new=true}".into()]).is_err());
    }
    write(project.join(".kuru/config.toml"), "memory.seal_new=true");
    write(&explicit, "memory.seal_new=false");
    assert!(Config::load_memory(Some(&user), &project, None).is_err());
    assert!(Config::load_memory(Some(&user), &project, Some(&explicit)).is_err());
}

#[test]
fn legacy_memory_service_idle_key_has_schema_parser_parity() {
    let validator = schema();
    assert_eq!(Config::default().memory.service_idle_timeout_secs, 30);
    for seconds in [0, 30, 300] {
        let text = format!("[memory]\nservice_idle_timeout_secs={seconds}");
        assert!(validator.is_valid(&json_from_toml(&text)), "schema: {text}");
        assert_eq!(
            parse_config(&text)
                .unwrap()
                .memory
                .service_idle_timeout_secs,
            seconds
        );
    }
}

/// The forward-compatibility policy is documented, so the rejection has to say
/// it rather than leave the reader with a bare type error.
#[test]
fn unknown_keys_are_rejected_with_the_documented_forward_compatibility_message() {
    const POLICY: &str = "nknown keys are rejected: a configuration that needs a new key requires a newer Kuru version and never silently changes authority";
    for page in [
        include_str!("../../../docs/configuration.md"),
        include_str!("../../../apps/kuru-docs/reference/configuration.md"),
    ] {
        let flattened = page.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flattened.contains(POLICY), "documented policy drifted");
    }

    for text in [
        "unexpected=true",
        "[memory]\nunexpected=true",
        "[mcp.local]\ncommand='runner'\nunexpected=true",
        "[[permissions]]\naction='allow'\nselector={kind='native',name='file_write'}\nextra=true",
    ] {
        let error = format!("{:#}", parse_config(text).unwrap_err());
        assert!(error.contains(POLICY), "{text}: {error}");
        assert!(!error.contains("unexpected"), "{text}: {error}");
    }

    // An in-range key with an out-of-range value is not a forward-compatibility
    // rejection and must not borrow its message.
    let error = format!(
        "{:#}",
        parse_config("assumed_context_window_tokens=0").unwrap_err()
    );
    assert!(!error.contains(POLICY), "{error}");
}

#[test]
fn native_validation_keeps_cross_field_rules_authoritative() {
    for text in [
        "[mcp.local]\ncommand='runner'\nurl='https://example.test/mcp'",
        "[mcp.local]\nurl='https://example.test/mcp'\nargs=['invalid']",
        "mode='freudian'\nmax_parts=2",
    ] {
        assert!(parse_config(text).is_err(), "{text}");
    }
}

#[test]
fn a2a_header_schema_checks_structure_and_parser_checks_route_authority() {
    let validator = schema();
    let route = |url: &str, headers: &str| {
        format!("[external_agents]\npeer='{url}'\n[external_agent_headers.peer]\n{headers}")
    };
    for url in [
        "https://example.test/a2a",
        "http://127.0.0.1:9000",
        "http://[::1]",
    ] {
        let text = route(url, "Authorization='AGENT_AUTH'\nX-Tenant='TENANT_2'");
        assert!(validator.is_valid(&json_from_toml(&text)));
        assert_eq!(
            parse_config(&text).unwrap().external_agent_headers["peer"]["Authorization"],
            "AGENT_AUTH"
        );
    }
    let headers = (0..33)
        .map(|i| format!("X-Key{i}='VAR'\n"))
        .collect::<String>();
    for fields in [
        "Authorization='BAD-NAME'",
        "'bad name'='KEY'",
        "Host='KEY'",
        "a2A-Version='KEY'",
        "A2A-Extensions='KEY'",
        "Proxy-Authorization='KEY'",
        "Transfer-Encoding='KEY'",
        "Authorization='Bearer PRIVATE VALUE'",
        &headers,
    ] {
        let text = route("https://example.test", fields);
        assert!(!validator.is_valid(&json_from_toml(&text)), "{fields}");
        let error = parse_config(&text).expect_err("invalid A2A header");
        assert!(!format!("{error:#}").contains("PRIVATE VALUE"));
    }
    for text in [
        "[external_agent_headers.absent]\nX-Key='KEY'".into(),
        route("http://192.0.2.1", "X-Key='KEY'"),
        route("http://localhost.example.test", "X-Key='KEY'"),
        route("https://example.test", "X-Key='ONE'\nx-key='TWO'"),
    ] {
        assert!(parse_config(&text).is_err());
    }
    parse_config(&route("http://example.test", "")).unwrap();
}

#[test]
fn language_servers_require_a_command_and_disjoint_extensions() {
    let validator = schema();
    let config = "[[permissions]]\naction='deny'\nselector={kind='native',name='lsp'}\npath='private/**'\n[lsp.toml]\ncommand='taplo'\nargs=['lsp','stdio']\nextensions=['toml']";
    assert!(validator.is_valid(&json_from_toml(config)));
    parse_config(config).unwrap();
    for invalid in [
        "command='taplo'",
        "extensions=['toml']",
        "command=' '\nextensions=['toml']",
        "command='taplo'\nextensions=[]",
        "command='taplo'\nextensions=['.toml']",
        "command='taplo'\nextensions=['toml','toml']",
        "command='taplo'\nextensions=['toml']\nunknown=1",
    ] {
        let text = format!("[lsp.toml]\n{invalid}");
        assert!(!validator.is_valid(&json_from_toml(&text)), "{invalid}");
        assert!(parse_config(&text).is_err());
    }
    let overlap = format!("{config}\n[lsp.other]\ncommand='second'\nextensions=['TOML']");
    assert!(parse_config(&overlap).is_err());
    let workspace = TempDir::new().unwrap();
    let user = workspace.path().join("user.toml");
    let plain = ConfigSnapshot::parse(None, workspace.path(), None, InvocationOverrides::default())
        .unwrap();
    fs::write(
        &user,
        "[lsp.rust]\ncommand='rust-analyzer'\nextensions=['rs']",
    )
    .unwrap();
    let explicit = ConfigSnapshot::parse(
        Some(&user),
        workspace.path(),
        None,
        InvocationOverrides::default(),
    )
    .unwrap();
    assert_ne!(
        plain.manifest().full_digest(),
        explicit.manifest().full_digest(),
        "personal language commands can also execute project code"
    );
}

#[test]
fn mcp_catalog_controls_keep_native_and_schema_validation_in_parity() {
    let validator = schema();
    for text in [
        "[mcp.remote]\nurl='https://example.test/mcp'\nenabled=false\nallow_tools=['read_*']\ndeny_tools=['read_secret']\nheader_env={Authorization='MCP_AUTH'}",
        "[mcp.local]\ncommand='runner'\nenabled=true\nallow_tools=['inspect?']",
    ] {
        assert!(validator.is_valid(&json_from_toml(text)), "schema: {text}");
        parse_config(text).unwrap();
    }

    for text in [
        "[mcp.local]\ncommand='runner'\nheader_env={Authorization='MCP_AUTH'}",
        "[mcp.remote]\nurl='https://example.test/mcp'\nheader_env={Host='MCP_HOST'}",
        "[mcp.remote]\nurl='https://example.test/mcp'\nheader_env={'Last-Event-ID'='MCP_CURSOR'}",
        "[mcp.remote]\nurl='https://example.test/mcp'\nheader_env={'Mcp-Method'='MCP_METHOD'}",
        "[mcp.remote]\nurl='https://example.test/mcp'\nheader_env={'Mcp-Name'='MCP_NAME'}",
        "[mcp.remote]\nurl='https://example.test/mcp'\nheader_env={'MCP-PARAM-Site'='MCP_SITE'}",
        "[mcp.remote]\nurl='https://example.test/mcp'\nheader_env={'bad name'='MCP_AUTH'}",
        "[mcp.remote]\nurl='https://example.test/mcp'\nheader_env={Authorization='BAD-NAME'}",
        "[mcp.remote]\nurl='https://example.test/mcp'\nallow_tools=['bad[set]']",
        "[mcp.remote]\nurl='https://example.test/mcp'\ndeny_tools=['']",
    ] {
        assert!(!validator.is_valid(&json_from_toml(text)), "schema: {text}");
        assert!(parse_config(text).is_err(), "parser: {text}");
    }

    let too_many = (0..129)
        .map(|index| format!("'tool{index}'"))
        .collect::<Vec<_>>()
        .join(",");
    let text = format!("[mcp.remote]\nurl='https://example.test/mcp'\nallow_tools=[{too_many}]");
    assert!(!validator.is_valid(&json_from_toml(&text)));
    assert!(parse_config(&text).is_err());

    let too_many = (0..33)
        .map(|index| format!("X-Header-{index}='MCP_HEADER_{index}'"))
        .collect::<Vec<_>>()
        .join(",");
    let text = format!("[mcp.remote]\nurl='https://example.test/mcp'\nheader_env={{{too_many}}}");
    assert!(!validator.is_valid(&json_from_toml(&text)));
    assert!(parse_config(&text).is_err());
}

#[test]
fn mcp_oauth_keeps_native_and_schema_validation_in_parity() {
    let validator = schema();
    for text in [
        "[mcp.remote]\nurl='https://example.test/mcp'\nheader_env={X-Tenant='MCP_TENANT'}\n[mcp.remote.oauth]\nenabled=true\nclient_id='kuru'\nclient_secret_env='MCP_SECRET'\nscopes=['files:read']",
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nclient_metadata_url='https://client.example.test/kuru.json'",
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nclient_metadata_url='https://Client.example.test:443/kuru.json'",
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true",
        "[mcp.remote]\nurl='https://example.test/mcp'\nheader_env={Authorization='MCP_AUTH'}\n[mcp.remote.oauth]\nenabled=false",
    ] {
        assert!(validator.is_valid(&json_from_toml(text)), "schema: {text}");
        parse_config(text).unwrap();
    }

    for text in [
        "[mcp.local]\ncommand='runner'\n[mcp.local.oauth]\nenabled=true",
        "[mcp.remote]\nurl='http://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true",
        "[mcp.remote]\nurl='https://example.test/mcp'\nheader_env={Authorization='MCP_AUTH'}\n[mcp.remote.oauth]\nenabled=true",
        "[mcp.remote]\nurl='https://example.test/mcp'\nheader_env={'Proxy-Authorization'='MCP_AUTH'}\n[mcp.remote.oauth]\nenabled=true",
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nclient_id='a'\nclient_metadata_url='https://client.example.test/kuru.json'",
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nclient_secret_env='MCP_SECRET'",
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nclient_metadata_url='http://client.example.test/kuru.json'",
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nclient_metadata_url='https://client.example.test'",
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nclient_metadata_url='https://client.example.test/'",
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nclient_metadata_url='https://client.example.test?doc=/kuru.json'",
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nscopes=['same','same']",
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nscopes=['bad scope']",
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nrefresh_token='secret'",
    ] {
        assert!(!validator.is_valid(&json_from_toml(text)), "schema: {text}");
        assert!(parse_config(text).is_err(), "parser: {text}");
    }

    // The native OAuth credential format limits client IDs to 2048 bytes.
    for bytes in [2048, 2049] {
        let prefix = "https://client.example.test/";
        let url = format!("{prefix}{}", "x".repeat(bytes - prefix.len()));
        let text = format!(
            "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nclient_metadata_url='{url}'"
        );
        assert_eq!(validator.is_valid(&json_from_toml(&text)), bytes == 2048);
        assert_eq!(parse_config(&text).is_ok(), bytes == 2048);
    }

    let too_many = (0..65)
        .map(|index| format!("'scope:{index}'"))
        .collect::<Vec<_>>()
        .join(",");
    let text = format!(
        "[mcp.remote]\nurl='https://example.test/mcp'\n[mcp.remote.oauth]\nenabled=true\nscopes=[{too_many}]"
    );
    assert!(!validator.is_valid(&json_from_toml(&text)));
    assert!(parse_config(&text).is_err());
}

#[test]
fn scheduled_permission_uses_the_checked_rules_and_cannot_set_contact_preferences() {
    use kuru_core::{PermissionAction, PermissionSelector};

    let selector = PermissionSelector::Checkin {};
    assert_eq!(
        Config::default().permission_decision(&selector, None),
        PermissionAction::Ask
    );
    let grant = "[[permissions]]\naction='allow'\nselector={kind='checkin'}\n";
    let deny = "[[permissions]]\naction='deny'\nselector={kind='checkin'}\n";
    let schema = schema();
    assert!(
        parse_config(grant)
            .unwrap()
            .check_scheduled_delivery()
            .is_ok()
    );
    for rules in [format!("{grant}{deny}"), format!("{deny}{grant}")] {
        assert!(schema.is_valid(&json_from_toml(&rules)));
        assert!(
            parse_config(&rules)
                .unwrap()
                .check_scheduled_delivery()
                .is_err()
        );
    }
    for changed in [
        grant.replace("checkin'", "checkin',destination='other'"),
        format!("{grant}path='**'\n"),
        "checkins={daily_limit=20}".to_owned(),
    ] {
        assert!(!schema.is_valid(&json_from_toml(&changed)));
        assert!(parse_config(&changed).is_err());
    }
}

#[test]
fn permission_schema_and_parser_agree_on_documented_and_invalid_rules() {
    let validator = schema();
    let documented = concat!(
        "allow_write=false\n",
        "[[permissions]]\naction='ask'\nselector={kind='native',name='file_write'}\npath='src/**'\n",
        "[[permissions]]\naction='ask'\nselector={kind='native',name='image_read'}\npath='diagrams/**'\n",
        "[[permissions]]\naction='ask'\nselector={kind='native',name='ask_user'}\n",
        "[[permissions]]\naction='ask'\nselector={kind='native',name='web_search'}\n",
        "[[permissions]]\naction='ask'\nselector={kind='native',name='delegate'}\n",
        "[[permissions]]\naction='ask'\nselector={kind='native',name='shell_start'}\n",
        "[[permissions]]\naction='deny'\nselector={kind='native',name='shell_poll'}\n",
        "[[permissions]]\naction='allow'\nselector={kind='native',name='shell_kill'}\n",
        "[[permissions]]\naction='deny'\nselector={kind='native',name='shell'}\n",
        "[[permissions]]\naction='ask'\nselector={kind='mcp',alias='local_service',tool='write_document'}\n",
        "[[permissions]]\naction='deny'\nselector={kind='mcp_resource',alias='local_service',uri='manual://staff/*'}\n",
        "[[permissions]]\naction='ask'\nselector={kind='mcp_prompt',alias='local_service',prompt='review'}\n",
        "[[permissions]]\naction='allow'\nselector={kind='mcp_server',name='pool_state'}\n",
        "[[permissions]]\naction='ask'\nselector={kind='mcp_server',name='ask_pool'}\n",
        "[[permissions]]\naction='deny'\nselector={kind='mcp_server',name='remember'}\n",
        "[[permissions]]\naction='ask'\nselector={kind='a2a',alias='research_peer'}\n",
        "[mcp.local_service]\ncommand='runner'\n",
        "[external_agents]\nresearch_peer='https://example.test/a2a'\n"
    );
    assert!(validator.is_valid(&json_from_toml(documented)));
    assert_eq!(parse_config(documented).unwrap().permissions.len(), 16);

    for rule in [
        "action='permit'\nselector={kind='native',name='file_write'}",
        "action='allow'\nselector={kind='native',name='ask_user'}\npath='src/**'",
        "action='allow'\nselector={kind='native',name='web_search'}\npath='src/**'",
        "action='allow'\nselector={kind='native',name='delegate'}\npath='src/**'",
        "action='allow'\nselector={kind='native',name='shell_start'}\npath='src/**'",
        "action='allow'\nselector={kind='native',name='shell_poll'}\npath='src/**'",
        "action='allow'\nselector={kind='native',name='shell_kill'}\npath='src/**'",
        "action='allow'\nselector={kind='native',name='missing'}",
        "action='allow'\nselector={kind='native',name='read_image'}",
        "action='allow'\nselector={kind='native',name='file_write',description='anything'}",
        "action='allow'\nselector={kind='native',name='file_write'}\nextra=true",
        "action='allow'\nselector={kind='native',name='file_write'}\npath='/absolute'",
        "action='allow'\nselector={kind='native',name='file_write'}\npath='src/../secret'",
        "action='allow'\nselector={kind='native',name='file_write'}\npath='src/a**b'",
        "action='allow'\nselector={kind='native',name='file_write'}\npath='src/[ab]'",
        "action='allow'\nselector={kind='native',name='shell'}\npath='src/**'",
        "action='allow'\nselector={kind='mcp_server',name='unlisted'}",
        "action='allow'\nselector={kind='mcp_server',name='pool_state',alias='local'}",
        "action='deny'\nselector={kind='mcp_resource',alias='local_service'}",
        "action='deny'\nselector={kind='mcp_resource',alias='local_service',uri=''}",
        "action='deny'\nselector={kind='mcp_resource',alias='local_service',uri='ref:a b'}",
        "action='deny'\nselector={kind='mcp_resource',alias='local_service',uri='ref:*',tool='read'}",
        "action='ask'\nselector={kind='mcp_prompt',alias='',prompt='review'}",
        "action='ask'\nselector={kind='mcp_prompt',alias='local_service',prompt=''}",
        "action='ask'\nselector={kind='mcp_prompt',alias='local_service',prompt='review',uri='ref:*'}",
    ] {
        let text = format!("[[permissions]]\n{rule}");
        assert!(
            !validator.is_valid(&json_from_toml(&text)),
            "schema: {text}"
        );
        assert!(parse_config(&text).is_err(), "parser: {text}");
    }

    // Unicode scalar counts, rather than UTF-8 byte counts, match the schema's
    // maxLength contract. The same C0, DEL and C1 controls are forbidden.
    for pattern in ["1:report", &"é".repeat(512)] {
        let text = format!(
            "[[permissions]]\naction='ask'\nselector={{kind='native',name='file_read'}}\npath='{pattern}'"
        );
        assert!(validator.is_valid(&json_from_toml(&text)), "schema: {text}");
        parse_config(&text).unwrap();
    }
    let oversized = "é".repeat(513);
    let text = format!(
        "[[permissions]]\naction='ask'\nselector={{kind='native',name='file_read'}}\npath='{oversized}'"
    );
    assert!(!validator.is_valid(&json_from_toml(&text)));
    assert!(parse_config(&text).is_err());
    for (length, accepted) in [(256, true), (257, false)] {
        let tool = "é".repeat(length);
        let text = format!(
            "[[permissions]]\naction='ask'\nselector={{kind='mcp',alias='files',tool='{tool}'}}\n[mcp.files]\ncommand='runner'"
        );
        assert_eq!(validator.is_valid(&json_from_toml(&text)), accepted);
        assert_eq!(parse_config(&text).is_ok(), accepted);
    }
    for control in ['\u{7f}', '\u{85}'] {
        let path = format!("src/{control}");
        let value = serde_json::json!({"permissions":[{
            "action":"ask", "selector":{"kind":"native","name":"file_read"}, "path":path
        }]});
        assert!(!validator.is_valid(&value));
        let text = format!(
            "[[permissions]]\naction='ask'\nselector={{kind='native',name='file_read'}}\npath='src/{control}'"
        );
        assert!(parse_config(&text).is_err());
        let value = serde_json::json!({"permissions":[{
            "action":"ask", "selector":{"kind":"mcp","alias":"files","tool":format!("write{control}")}
        }]});
        assert!(!validator.is_valid(&value));
    }
}

#[test]
fn update_notice_schema_matches_personal_native_preference() {
    let dir = TempDir::new().unwrap();
    let user = dir.path().join("user.toml");
    let validator = schema();
    for (text, accepted) in [
        ("[update]\nnotice=true", true),
        ("[update]\nnotice=false", true),
        ("[update]\nnotice='yes'", false),
        ("[update]\nunknown=true", false),
    ] {
        assert_eq!(validator.is_valid(&json_from_toml(text)), accepted);
        write(&user, text);
        assert_eq!(
            Config::load(Some(&user), dir.path(), None).is_ok(),
            accepted
        );
    }
    assert!(!Config::default().update.notice);
    assert!(managed_schema().is_valid(&json_from_toml("[constraints.update]\nnotice=false")));
}

#[test]
fn codex_part_choices_follow_personal_layers_and_keep_closed_schema() {
    use kuru_core::{Mode, ModelOrigin, ModelPreference, ProjectPreferences};
    for malformed in [
        r#"{"model":"a","model":"b"}"#,
        r#"{"model":"a","effort":null,"effort":"b"}"#,
        r#"{"model":null}"#,
        r#"{"model":"a","route":"other"}"#,
        r#"["a","b"]"#,
    ] {
        assert!(
            serde_json::from_str::<ModelPreference>(malformed).is_err(),
            "{malformed}"
        );
    }
    let validator = schema();
    for (source, expected) in [
        (
            "[codex_parts.ifs.Builder]\nmodel='future'\neffort='very-deep'",
            true,
        ),
        ("[codex_parts.jungian.'A name']\nmodel='future'", true),
        ("[codex_parts.invalid.Builder]\nmodel='future'", false),
        (
            "[codex_parts.ifs.Builder]\nprovider='responses'\nmodel='future'",
            false,
        ),
        ("[codex_parts.ifs.Builder]\neffort='only'", false),
        ("[codex_parts.ifs]\nBuilder=['positional','effort']", false),
        ("[codex_parts.ifs.Builder]\nmodel=' '", false),
        ("[codex_parts.ifs.Builder]\nmodel='x'\neffort=''", false),
        ("[codex_parts.ifs.' ']\nmodel='x'", false),
        ("[codex_parts.ifs.Builder]\nmodel=\"x\\n\"", false),
        ("[model_settings]\nremembered={}", false),
    ] {
        assert_eq!(
            validator.is_valid(&json_from_toml(source)),
            expected,
            "schema: {source}"
        );
        assert_eq!(parse_config(source).is_ok(), expected, "native: {source}");
    }
    let root = TempDir::new().unwrap();
    let project = root.path().join("project");
    let user = root.path().join("user.toml");
    let local = root.path().join("local.toml");
    let discovered = project.join(".kuru/config.local.toml");
    write(&user, "[codex_parts.ifs.id]\nmodel='user'");
    write(
        project.join(".kuru/config.toml"),
        "[codex_parts.ifs.Builder]\nmodel='project'",
    );
    write(&local, "[codex_parts.ifs.id]\nmodel='explicit'");
    let mut prefs = ProjectPreferences::default();
    assert_eq!(
        serde_json::to_value(&prefs).unwrap(),
        serde_json::json!({"mode":null, "providers":{}})
    );
    prefs.codex_parts.entry(Mode::Ifs).or_default().insert(
        "id".into(),
        ModelPreference {
            model: "remembered".into(),
            effort: None,
        },
    );
    assert_eq!(
        serde_json::from_str::<ProjectPreferences>(&serde_json::to_string(&prefs).unwrap())
            .unwrap(),
        prefs
    );
    for (remembered, have_local, explicit, typed, expected) in [
        (false, false, false, false, "project"),
        (true, false, false, false, "remembered"),
        (true, true, false, false, "local"),
        (true, true, true, false, "explicit"),
        (true, true, true, true, "invocation"),
    ] {
        let overrides = InvocationOverrides {
            typed_config: if typed {
                vec!["codex_parts.ifs.Builder.model='invocation'".into()]
            } else {
                vec![]
            },
            ..InvocationOverrides::default()
        };
        let snapshot = ConfigSnapshot::parse_with_layers(
            Some(&user),
            &project,
            have_local.then_some((&discovered, "[codex_parts.ifs.Builder]\nmodel='local'")),
            explicit.then_some(&local),
            None,
            overrides,
        )
        .unwrap();
        let empty = ProjectPreferences::default();
        let config = snapshot
            .finalize(if remembered { &prefs } else { &empty })
            .unwrap();
        let (choice, source) = config
            .personal_model(Mode::Ifs, "id", Some("builder"))
            .unwrap();
        assert_eq!(choice.model, expected);
        assert_eq!(source == ModelOrigin::Saved, expected == "remembered");
        assert!(
            config
                .personal_model(Mode::Freudian, "id", Some("builder"))
                .is_none()
        );
        assert!(
            config
                .personal_model(Mode::Ifs, "different-id", None)
                .is_none()
        );
    }

    for selector in ["id", "Builder"] {
        let local = format!("[codex_parts.ifs.{selector}]\neffort='custom'");
        let snapshot = ConfigSnapshot::parse_with_layers(
            Some(&user),
            &project,
            Some((&discovered, &local)),
            None,
            None,
            InvocationOverrides::default(),
        )
        .unwrap();
        let config = snapshot.finalize(&prefs).unwrap();
        let (choice, source) = config
            .personal_model(Mode::Ifs, "id", Some("Builder"))
            .unwrap();
        assert_eq!(choice.model, "remembered");
        assert_eq!(choice.effort.as_deref(), Some("custom"));
        assert_eq!(source, ModelOrigin::Configured);
        let other = snapshot.finalize(&ProjectPreferences::default()).unwrap();
        let (original, _) = other
            .personal_model(Mode::Ifs, "id", Some("Builder"))
            .unwrap();
        assert_eq!(
            original.model,
            if selector == "id" { "user" } else { "project" }
        );
    }
}

#[test]
fn model_locks_survive_snapshot_finalization_and_automatic_discovery() {
    use kuru_core::{Mode, ModelInfo, ModelMetadata, ModelPreference, ProjectPreferences};
    let root = TempDir::new().unwrap();
    let project = root.path().join("project");
    fs::create_dir(&project).unwrap();
    let managed = root.path().join("managed.toml");
    write(
        &managed,
        "[defaults]\neffort='next'\n[constraints]\nmodel='auto'\neffort='next'",
    );
    let mut config = ConfigSnapshot::parse_with_layers(
        None,
        &project,
        None,
        None,
        Some(&managed),
        InvocationOverrides::default(),
    )
    .unwrap()
    .finalize(&ProjectPreferences::default())
    .unwrap();
    let model = ModelInfo {
        id: "selected".into(),
        name: "Selected".into(),
        efforts: vec![],
        default_effort: Some("other".into()),
        metadata: ModelMetadata::default(),
    };
    config.select_automatic_model(&model);
    config.validate().unwrap();
    assert_eq!(config.effort.as_deref(), Some("next"));
    assert!(config.model_settings.check("other", Some("next")).is_err());
    assert!(config.model_settings.check("selected", None).is_err());
    assert!(config.model_settings.constrained());
    config.effort = None;
    assert!(config.validate().is_err());

    write(
        &managed,
        "[defaults.codex_parts.ifs.Builder]\nmodel='anchor'\n[constraints.codex_parts.ifs.Builder]\nmodel='anchor'",
    );
    let config = ConfigSnapshot::parse_with_layers(
        None,
        &project,
        None,
        None,
        Some(&managed),
        InvocationOverrides::default(),
    )
    .unwrap()
    .finalize(&ProjectPreferences::default())
    .unwrap();
    let choice = ModelPreference {
        model: "new".into(),
        effort: None,
    };
    assert!(
        config
            .model_settings
            .check_part(Mode::Ifs, "id", Some("builder"), &choice)
            .is_err()
    );
    config
        .model_settings
        .check_part(Mode::Jungian, "id", Some("builder"), &choice)
        .unwrap();
}

#[test]
fn codex_deliberation_pairs_match_the_schema_and_retained_model_constraints() {
    let validator = schema();
    for (source, accepted) in [
        (
            "[codex_deliberation]\nmodel='future'\neffort='unseen'",
            true,
        ),
        ("codex_deliberation={model='fast'}", true),
        ("codex_deliberation=['fast','low']", false),
        ("[codex_deliberation]\nprovider='x'\nmodel='fast'", false),
        ("[codex_deliberation]\neffort='low'", false),
        ("[codex_deliberation]\nmodel=' '", false),
        ("[codex_deliberation]\nmodel='fast'\neffort=''", false),
    ] {
        assert_eq!(
            validator.is_valid(&json_from_toml(source)),
            accepted,
            "{source}"
        );
        assert_eq!(parse_config(source).is_ok(), accepted, "{source}");
    }
    assert!(Config::default().deliberation_tier().is_none());
    let root = TempDir::new().unwrap();
    let managed = root.path().join("managed.toml");
    let project = root.path().join("project");
    let raw = "[defaults]\nmodel='large'\n[constraints]\nmodel='large'";
    assert!(managed_schema().is_valid(&json_from_toml(raw)));
    write(&managed, raw);
    for provider in ["codex", "responses", "demo"] {
        write(
            project.join(".kuru/config.toml"),
            &format!("provider='{provider}'\n[codex_deliberation]\nmodel='small'"),
        );
        let config = ConfigSnapshot::parse_with_layers(
            None,
            &project,
            None,
            None,
            Some(&managed),
            InvocationOverrides::default(),
        )
        .and_then(|snapshot| snapshot.finalize(&Default::default()));
        if provider == "codex" {
            assert!(
                config
                    .unwrap_err()
                    .to_string()
                    .contains("managed constraint")
            );
        } else {
            assert!(config.unwrap().deliberation_tier().is_none());
        }
    }
}

#[test]
fn reference_syntax_and_documented_personal_example_match_the_parser() {
    let validator = schema();
    for page in [
        include_str!("../../../docs/configuration.md"),
        include_str!("../../../apps/kuru-docs/reference/configuration.md"),
    ] {
        let (_, example) = page.split_once("## Environment references").unwrap();
        let (_, example) = example.split_once("```toml\n").unwrap();
        let (example, _) = example.split_once("\n```").unwrap();
        assert!(validator.is_valid(&json_from_toml(example)));
        let root = TempDir::new().unwrap();
        let user = root.path().join("user.toml");
        write(&user, example);
        let snapshot = ConfigSnapshot::parse(
            Some(&user),
            root.path(),
            None,
            InvocationOverrides::default(),
        )
        .unwrap();
        assert!(
            snapshot
                .snapshot_toml()
                .unwrap()
                .contains("${KURU_EXAMPLE_MODEL:-auto}")
        );
    }
    for text in [
        "model='${MISSING:-default}'\neffort='${DEPTH}'",
        "memory.dolt_binary='${INSTALL}/dolt'",
        "mcp.dev={url='${URL}',oauth={enabled=true,client_metadata_url='${DOCUMENT}'}}",
        "hooks.pre_turn=[{command='${RUNNER}',args=['$${USER}']}]",
        "external_agents.remote='${BASE}/agent'",
        "api_base='${URL}'",
        "lsp.rust={command='${BIN}',args=['${FLAGS}'],extensions=['rs']}",
    ] {
        assert!(validator.is_valid(&json_from_toml(text)), "{text}");
    }
    for text in [
        "model='${}'",
        "model='${1BAD}'",
        "model='${X:-${NESTED}}'",
        "mcp.t.command='${BAD'",
        "api_key_env='${ENV}'",
    ] {
        assert!(!validator.is_valid(&json_from_toml(text)), "{text}");
    }
    let managed = managed_schema();
    assert!(managed.is_valid(&json_from_toml("defaults.model='${M}'")));
    assert!(!managed.is_valid(&json_from_toml("constraints.model='${M}'")));
    assert!(!managed.is_valid(&json_from_toml(
        "constraints.mcp.client={command='tool',args=['${ARG}']}"
    )));
}

#[test]
fn effort_reset_is_not_omission_or_a_reserved_name() {
    use kuru_core::{ChoiceTarget, ConfigChoice, ProjectPreferences};
    let schema = schema();
    let dir = TempDir::new().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let project = root.join(".kuru/config.toml");
    let local = root.join(".kuru/config.local.toml");
    let project_text = "effort = 'deep'\r\n[ui]\r\ntheme='dark'\r\n";
    write(&project, project_text);
    let load = |text: &str| {
        ConfigSnapshot::parse_with_layers(
            None,
            &root,
            Some((&local, text)),
            None,
            None,
            InvocationOverrides::default(),
        )
    };
    let saved = ProjectPreferences::default();
    for (text, expected) in [
        ("", Some("deep")),
        ("effort=false", None),
        ("effort='default'", Some("default")),
        ("effort='new effort'", Some("new effort")),
    ] {
        assert!(schema.is_valid(&json_from_toml(text)));
        let effective = load(text).unwrap().finalize(&saved).unwrap();
        assert_eq!(effective.effort.as_deref(), expected);
    }
    assert!(!schema.is_valid(&json_from_toml("effort=true")));
    assert!(load("effort=true").is_err());
    let contents = "# preamble\r\n'effort'  =  '''prior''' # note\r\n[ui]\r\ntheme='dark'\r\n";
    let snapshot = load(contents).unwrap();
    let planned = snapshot
        .plan_choice(
            ChoiceTarget::Local,
            Some(contents),
            &ConfigChoice::Effort(None),
            &saved,
        )
        .unwrap();
    assert_eq!(planned.contents, contents.replace("'''prior'''", "false"));
    assert!(planned.shadowed_by.is_none());
    assert_eq!(
        snapshot.finalize(&saved).unwrap().effort.as_deref(),
        Some("prior")
    );
    assert!(
        snapshot
            .plan_choice(
                ChoiceTarget::Local,
                Some("# rival"),
                &ConfigChoice::Effort(None),
                &saved
            )
            .is_err()
    );
    let literal = "provider/${literal} and '\"";
    let model = snapshot
        .plan_choice(
            ChoiceTarget::Local,
            Some(contents),
            &ConfigChoice::Model(literal.into()),
            &saved,
        )
        .unwrap();
    assert!(model.contents.ends_with(&format!("\r\n{contents}")));
    assert_eq!(
        load(&model.contents)
            .unwrap()
            .finalize(&saved)
            .unwrap()
            .model,
        literal
    );
    let hidden = snapshot
        .plan_choice(
            ChoiceTarget::Project,
            Some(project_text),
            &ConfigChoice::Effort(Some("later".into())),
            &saved,
        )
        .unwrap();
    assert!(
        hidden
            .shadowed_by
            .unwrap()
            .as_str()
            .contains("config.local.toml")
    );
}

#[test]
fn managed_default_effort_is_enforced_even_when_a_file_masks_an_edit() {
    use kuru_core::{ChoiceTarget, ConfigChoice, ProjectPreferences};
    let folder = TempDir::new().unwrap();
    let root = folder.path().canonicalize().unwrap();
    let policy = root.join("policy.toml");
    let project = root.join("workspace");
    fs::create_dir(&project).unwrap();
    let local = project.join(".kuru/config.local.toml");
    write(&policy, "[constraints]\neffort = false\n");
    let capture = |text: &str| {
        ConfigSnapshot::parse_with_layers(
            None,
            &project,
            Some((&local, text)),
            None,
            Some(&policy),
            InvocationOverrides::default(),
        )
        .unwrap()
    };
    let saved = ProjectPreferences::default();
    assert!(capture("effort='default'").finalize(&saved).is_err());
    let pinned = capture("effort=false");
    let mut config = pinned.finalize(&saved).unwrap();
    config.select_automatic_model(&kuru_core::ModelInfo {
        id: "future".into(),
        name: "Future".into(),
        efforts: vec![],
        default_effort: Some("medium".into()),
        metadata: kuru_core::ModelMetadata::default(),
    });
    config.validate().unwrap();
    assert_eq!(config.effort, None);
    assert!(config.model_settings.check("future", None).is_ok());
    assert!(config.model_settings.check("future", Some("low")).is_err());
    assert!(
        pinned
            .plan_choice(
                ChoiceTarget::Project,
                None,
                &ConfigChoice::Effort(Some("low".into())),
                &saved
            )
            .is_err()
    );
    assert!(
        pinned
            .plan_choice(
                ChoiceTarget::Project,
                None,
                &ConfigChoice::Model("".into()),
                &saved
            )
            .is_err()
    );
}

#[test]
fn workspace_package_names_and_digests_are_bounded_data() {
    let validator = schema();
    let sha = "1f".repeat(32);
    let valid = format!("[packages]\nfield-notes='{sha}'");
    assert!(validator.is_valid(&json_from_toml(&valid)));
    assert_eq!(parse_config(&valid).unwrap().packages["field-notes"], sha);
    for input in [
        format!("[packages]\n'field--notes'='{sha}'"),
        format!("[packages]\n'_bad'='{sha}'"),
        format!("[packages]\n{}='{sha}'", "x".repeat(65)),
        format!("[packages]\nfield='{}'", sha.to_uppercase()),
        format!("[packages]\nfield='{}'", &sha[1..]),
        "[packages]\nfield='https://example.test/file'".into(),
        (0..33)
            .map(|i| format!("packages.field{i}='{sha}'\n"))
            .collect(),
    ] {
        assert!(!validator.is_valid(&json_from_toml(&input)), "{input}");
        assert!(parse_config(&input).is_err(), "{input}");
    }
}

#[test]
fn provider_sections_match_layer_schema_and_require_independent_final_connections() {
    let schema = schema();
    let section = "protocol='responses'\napi_base='https://one.example/v1'\napi_key_env='ONE_KEY'";
    let pair = format!(
        "provider='private-2'\n[providers.one]\n{section}\n[providers.private-2]\nprotocol='responses'\napi_base='http://127.0.0.1:8080/v1'\napi_key_env='SECOND_KEY'"
    );
    let check = |text: &str, valid: bool| {
        assert_eq!(
            schema.is_valid(&json_from_toml(text)),
            valid,
            "schema: {text}"
        );
        assert_eq!(parse_config(text).is_ok(), valid, "parser: {text}");
    };
    check(&pair, true);
    let pool = "api_key_pool=['ONE_KEY','SPARE']";
    check(&pair.replace("api_key_env='ONE_KEY'", pool), true);
    check(
        &format!("provider='responses'\n[providers.responses]\n{pool}"),
        true,
    );
    check(
        &format!("api_key_env='ONE'\n[providers.responses]\n{pool}"),
        false,
    );
    check(
        &format!("[providers.other]\napi_key_env='ONE'\n{pool}"),
        false,
    );
    check(&format!("[providers.codex]\n{pool}"), false);
    for invalid in [
        "[]",
        "['ONE']",
        "['ONE','ONE']",
        "['ONE','TWO','THREE','FOUR']",
        "['ONE',3]",
        "['ONE','bad-var']",
        "['ONE','${CREDENTIAL}']",
    ] {
        check(&format!("providers.other.api_key_pool={invalid}"), false);
    }
    for key in [
        "",
        "\napi_key_env='LOCAL_KEY'",
        "\napi_key_pool=['ONE','TWO','THREE']",
    ] {
        let chat = format!(
            "provider='studio'\n[providers.studio]\nprotocol='chat-completions'\napi_base='http://127.0.0.1:9080/v1'{key}"
        );
        check(&chat, true);
        check(&chat.replace("studio", "responses"), false);
    }
    check(
        "[providers.hidden]\nprotocol='chat-completions'\napi_key_env='bad-key'",
        false,
    );
    assert!(
        parse_config(
            "api_base='https://api.example'\nproviders.hidden.protocol='chat-completions'"
        )
        .is_err()
    );
    check(
        "provider='responses'\n[providers.responses]\napi_key_env='_KEY'",
        true,
    );
    check(
        "api_base='https://one.example'\nproviders.responses.api_key_env='_KEY'",
        true,
    );
    check("provider='anthropic'\n[providers.anthropic]", true);
    check(
        "provider='anthropic'\nproviders.anthropic.api_key_pool=['A','B']",
        true,
    );
    check(
        "[providers.anthropic]\nprotocol='messages'\napi_key_env='PRIVATE_ACCESS'",
        true,
    );
    check(
        "provider='second'\n[providers.second]\nprotocol='messages'\napi_key_env='SECOND_KEY'\napi_base='https://other.example/v1'",
        true,
    );
    for invalid in [
        "[providers.codex]",
        "[providers.demo]",
        "[providers.anthropic]\nprotocol='responses'",
        "[providers.responses]\nprotocol='messages'",
        "[providers.'bad.name']",
        "[providers.responses]\nprotocol='other'",
        "[providers.responses]\nmodel='bad'",
        "providers.secret=[]",
        "api_base='https://one.example'\nproviders.responses.api_base='https://one.example'",
        "api_key_env='KEY'\nproviders.responses.api_key_env='KEY'",
        "providers.other.api_base='ftp://one.example'",
        "providers.other.api_base='https://embedded:secret@one.example'",
        "providers.other.api_base='https://one.example/#fragment'",
        "providers.other.api_base='${MALFORMED'",
        "providers.other.api_key_env='2NO'",
        "providers.other.effort='high'",
    ] {
        check(invalid, false);
    }
    let managed = managed_schema();
    assert!(managed.is_valid(&json_from_toml(
        "constraints.providers.two.api_base='https://two.example'"
    )));
    assert!(!managed.is_valid(&json_from_toml(
        "constraints.api_key_env='KEY'\nconstraints.providers.responses.api_key_env='KEY'"
    )));
    let layer = "[providers.two]\napi_base='https://two.example'";
    assert!(schema.is_valid(&json_from_toml(layer)));
    assert!(
        parse_config(layer).is_err(),
        "no implicit protocol or credential"
    );
    assert!(parse_config("api_base='https://one.example'\n[providers.two]\nprotocol='responses'\napi_key_env='KEY'").is_err());
    assert!(parse_config("api_key_env='KEY'\n[providers.two]\nprotocol='responses'\napi_base='https://one.example'").is_err());
    assert!(parse_config("provider='undefined'").is_err());

    let mut full = (0..64)
        .map(|n| format!("[providers.p{n}]\n{section}\n"))
        .collect::<String>();
    check(&full, true);
    full.push_str(&format!("[providers.p64]\n{section}"));
    check(&full, false);
}

#[test]
fn provider_model_assumptions_are_literal_bounded_layered_values() -> anyhow::Result<()> {
    let validator = schema();
    let complete = "[providers.responses.models.'org/name.v1:8b']\ncontext_window_tokens=16384\nmax_output_tokens=2048\ntools=true\nefforts=['normal','future']\nprices={input_per_million_usd='0.40',cached_input_per_million_usd='0',output_per_million_usd='1.60'}";
    assert!(validator.is_valid(&json_from_toml(complete)));
    parse_config(complete)?;
    for field in [
        "max_output_tokens=-1",
        "context_window_tokens=0",
        "max_output_tokens=2000001",
        "tools='true'",
        "enabled=true",
        "efforts=[]",
        "efforts=['']",
        "efforts=['x','x']",
        "efforts=['${PRIVATE}']",
        "efforts=['  ']",
        "prices={basis='pinned'}",
        "prices={input_per_million_usd='1e3'}",
        "prices={output_per_million_usd='.'}",
        "prices={cached_input_per_million_usd='-0.5'}",
        "prices={input_per_million_usd=0.5}",
    ] {
        let text = format!("[providers.responses.models.hidden]\n{field}");
        assert!(!validator.is_valid(&json_from_toml(&text)), "{field}");
        assert!(parse_config(&text).is_err(), "{field}");
    }
    for field in [
        "context_window_tokens=5\nmax_output_tokens=6",
        "prices={input_per_million_usd='1'}",
    ] {
        let text = format!("[providers.responses.models.hidden]\n{field}");
        assert!(parse_config(&text).is_err());
    }
    let mut names = (0..256)
        .map(|i| format!("providers.responses.models.m{i}.tools=true\n"))
        .collect::<String>();
    assert!(validator.is_valid(&json_from_toml(&names)));
    parse_config(&names)?;
    names.push_str("providers.responses.models.m256.tools=false");
    assert!(!validator.is_valid(&json_from_toml(&names)));
    assert!(parse_config(&names).is_err());
    let patch = "providers.responses.models.'org/name.v1:8b'.prices.output_per_million_usd='1.71'";
    assert!(validator.is_valid(&json_from_toml(patch)));
    let root = TempDir::new()?;
    let user = root.path().join("user.toml");
    let project = root.path().join("project");
    write(&user, complete);
    write(project.join(".kuru/config.toml"), patch);
    let config = ConfigSnapshot::parse_with_layers(
        Some(&user),
        &project,
        None,
        None,
        None,
        InvocationOverrides {
            provider: Some("responses".into()),
            typed_config: vec![
                "providers.responses.models={'org/name.v1:8b'={tools=false}}".into(),
            ],
            ..Default::default()
        },
    )?
    .finalize(&Default::default())?;
    let models = serde_json::to_value(config.provider_models())?;
    let entry = &models["org/name.v1:8b"];
    assert_eq!(entry["tools"], false);
    assert_eq!(entry["prices"]["input_per_million_usd"], "0.40");
    assert_eq!(entry["prices"]["output_per_million_usd"], "1.71");
    Ok(())
}

#[test]
fn part_models_bind_one_route_by_layer_then_identity() {
    use kuru_core::{Mode, ModelOrigin, ModelPreference, ProjectPreferences};
    let validator = schema();
    for (source, valid) in [
        ("[part_models.ifs.X]\nprovider='demo'\nmodel='m'", true),
        (
            "[part_models.ifs.X]\nprovider='codex'\nmodel='m'\neffort='deep'",
            true,
        ),
        ("[part_models.ifs]\nX=['demo','m']", false),
        ("[part_models.ifs.X]\nmodel='m'", false),
        ("[part_models.ifs.X]\nprovider='demo'", false),
        (
            "[part_models.ifs.X]\nprovider='demo'\nmodel='m'\nroute='r'",
            false,
        ),
        (
            "[part_models.ifs.X]\nprovider='demo'\nmodel='m'\neffort=' '",
            false,
        ),
        (
            "[part_models.ifs.X]\nprovider='${PROFILE}'\nmodel='m'",
            false,
        ),
        ("[part_models.ifs.' ']\nprovider='demo'\nmodel='m'", false),
    ] {
        assert_eq!(
            validator.is_valid(&json_from_toml(source)),
            valid,
            "schema: {source}"
        );
        assert_eq!(parse_config(source).is_ok(), valid, "native: {source}");
    }
    assert!(parse_config("[part_models.ifs.X]\nprovider='unknown'\nmodel='m'").is_err());
    let dir = TempDir::new().unwrap();
    let project = dir.path().join("project");
    let user = dir.path().join("user.toml");
    let local = project.join(".kuru/config.local.toml");
    let managed = dir.path().join("managed.toml");
    write(&managed, "[constraints]\nprovider='codex'");
    write(&user, "[part_models.ifs.id]\nprovider='demo'\nmodel='u'");
    write(
        project.join(".kuru/config.toml"),
        "[part_models.ifs.Reader]\nprovider='responses'\nmodel='r'",
    );
    let mut preferences = ProjectPreferences::default();
    preferences
        .codex_parts
        .entry(Mode::Ifs)
        .or_default()
        .insert(
            "id".into(),
            ModelPreference {
                model: "saved".into(),
                effort: None,
            },
        );
    let empty = ProjectPreferences::default();
    for (saved, local_file, expected) in [
        (false, "", ("responses", "r", ModelOrigin::Assigned)),
        (true, "", ("codex", "saved", ModelOrigin::Saved)),
        (
            true,
            "[part_models.ifs.Reader]\nprovider='demo'\nmodel='d'",
            ("demo", "d", ModelOrigin::Assigned),
        ),
        (
            true,
            "[part_models.ifs.Reader]\nprovider='demo'\nmodel='d'\n[codex_parts.ifs.id]\nmodel='exact'",
            ("codex", "exact", ModelOrigin::Configured),
        ),
        (
            true,
            "[part_models.ifs.id]\nprovider='demo'\nmodel='d'\n[codex_parts.ifs.id]\nmodel='legacy'",
            ("demo", "d", ModelOrigin::Assigned),
        ),
    ] {
        let capture = |locked: bool| {
            ConfigSnapshot::parse_with_layers(
                Some(&user),
                &project,
                Some((&local, local_file)),
                None,
                locked.then_some(managed.as_path()),
                Default::default(),
            )
            .unwrap()
            .finalize(if saved { &preferences } else { &empty })
            .unwrap()
        };
        let config = capture(false);
        let (provider, choice, origin) = config
            .part_selection(Mode::Ifs, "id", Some("reader"))
            .unwrap();
        assert_eq!((provider, choice.model.as_str(), origin), expected);
        assert!(
            config
                .part_selection(Mode::Jungian, "id", Some("Reader"))
                .is_none()
        );
        assert_eq!(
            capture(true)
                .model_settings
                .check_assignment(Mode::Ifs, "id", Some("Reader"), provider, &choice)
                .is_ok(),
            provider == "codex"
        );
    }
}

#[test]
fn provider_chain_shape_agrees_with_the_published_schema() {
    let validator = schema();
    let entry = "{provider='codex',model='base'}";
    let next = "{provider='demo',model='demo',effort='high'}";
    for (tail, valid) in [
        (format!("{entry},{next}"), true),
        (format!("{entry},{next},{entry}"), true),
        (format!("{entry},{{provider='anthropic',model='m'}}"), true),
        (String::new(), false),
        (entry.to_string(), false),
        (format!("{entry},{next},{entry},{next}"), false),
        (format!("{entry},{{provider='demo'}}"), false),
        (format!("{entry},{{model='m'}}"), false),
        (
            format!("{entry},{{provider='demo',model=' ',effort='hi'}}"),
            false,
        ),
        (
            format!("{entry},{{provider='demo',model='m',endpoint='other'}}"),
            false,
        ),
    ] {
        let source = format!("provider_chain=[{tail}]");
        assert_eq!(
            validator.is_valid(&json_from_toml(&source)),
            valid,
            "schema: {source}"
        );
        assert_eq!(parse_config(&source).is_ok(), valid, "native: {source}");
    }
}
