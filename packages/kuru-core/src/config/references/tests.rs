use super::*;
use std::cell::RefCell;

mod providers;

#[test]
fn messages_pool_identity_follows_the_selected_part_and_connection() -> Result<()> {
    let settings = r#"
provider="anthropic"
model="main"
[providers.anthropic]
api_key_pool=["MAIN","RESERVE"]
[providers.partner]
protocol="messages"
api_base="https://messages.example/v1"
api_key_pool=["PART","EXTRA"]
[part_models.freudian.Reality]
provider="partner"
model="assigned"
"#;
    for (name, first) in [("anthropic", "MAIN"), ("partner", "PART")] {
        let overrides = InvocationOverrides {
            provider: Some(name.to_owned()),
            ..Default::default()
        };
        let capture = snapshot(settings, "", "", overrides)?;
        assert_eq!(capture.api_route()?.unwrap().api_key_env(), Some(first));
        let config = capture.finalize_using(&Default::default(), &missing)?;
        assert_eq!(config.provider_key_pool()[0], first);
        assert_eq!(config.provider_route()?.api_key_env(), Some(first));
        let assigned = &config.part_models[&Mode::Freudian]["Reality"];
        assert_eq!(
            config.provider_route_for(&assigned.provider)?.api_key_env(),
            Some("PART")
        );
    }
    let routed = r#"
provider="demo"
providers.anthropic.api_base="${ASSIGNED_URL}"
[part_models.freudian.Reality]
provider="anthropic"
model="assigned"
"#;
    let config = user(routed)?.finalize_using(&Default::default(), &|name| {
        assert_eq!(name, "ASSIGNED_URL");
        Ok("https://assigned.example/v1".into())
    })?;
    assert_eq!(
        config.provider_route_for("anthropic")?.api(),
        Some((ProviderProtocol::Messages, "https://assigned.example/v1"))
    );
    for name in ["anthropic", "partner"] {
        let invalid = format!("providers.{name}.api_key_env='CONFLICT'");
        assert!(snapshot(settings, &invalid, "", Default::default()).is_err());
    }
    Ok(())
}

#[test]
fn messages_assignments_cannot_dispatch_an_automatic_model() {
    for (provider, settings) in [
        (
            "partner",
            r#"
[providers.partner]
protocol="messages"
api_base="https://messages.example/v1"
api_key_env="PART"
[part_models.freudian.Reality]
provider="partner"
model="auto"
"#,
        ),
        (
            "anthropic",
            r#"
provider_chain=[
    {provider="demo", model="demo"},
    {provider="anthropic", model="auto"}
]
"#,
        ),
    ] {
        let result = user(settings)
            .and_then(|snapshot| snapshot.finalize_using(&Default::default(), &missing));
        let Err(error) = result else {
            panic!("automatic Messages route accepted for {provider}");
        };
        assert!(
            format!("{error:#}").contains(&format!("--provider {provider} models")),
            "{error:#}"
        );
    }
}

fn snapshot(
    user: &str,
    repo: &str,
    managed: &str,
    overrides: InvocationOverrides,
) -> Result<ConfigSnapshot> {
    let dir = tempfile::tempdir()?;
    let project = dir.path().join("project");
    fs::create_dir_all(project.join(".kuru"))?;
    fs::write(project.join(".kuru/config.toml"), repo)?;
    let personal = dir.path().join("personal.toml");
    let policy = dir.path().join("policy.toml");
    fs::write(&personal, user)?;
    fs::write(&policy, managed)?;
    ConfigSnapshot::parse_with_layers(
        Some(&personal),
        &project,
        None,
        None,
        Some(&policy),
        overrides,
    )
}

fn user(text: &str) -> Result<ConfigSnapshot> {
    snapshot(text, "", "", InvocationOverrides::default())
}

fn missing(_: &str) -> std::result::Result<String, VarError> {
    Err(VarError::NotPresent)
}

#[test]
fn expands_only_winners_once_without_reparsing_or_logging_values() -> Result<()> {
    let written = r#"
model = "${OVERWRITTEN}"
[[hooks.pre_turn]]
command = "${BIN}"
args = ["one=${MESSAGE}", "$${SHOWN}", "$${", "${EMPTY:-unused}", "${ABSENT:-a b}"]
[mcp.child]
command = "${BIN}"
args = ["${MESSAGE}"]
env.KEY = "${ABSENT:-a different default}"
"#;
    let capture = snapshot(
        written,
        "",
        "",
        InvocationOverrides {
            typed_config: vec![r#"model="${ASSIGNMENT}""#.into()],
            model: Some("model-${ID}".into()),
            ..Default::default()
        },
    )?;
    let names = RefCell::new(Vec::new());
    let config = capture.finalize_using(&ProjectPreferences::default(), &|name| {
        names.borrow_mut().push(name.to_owned());
        match name {
            "ID" => Ok("x".into()),
            "BIN" => Ok("child".into()),
            "MESSAGE" => Ok(r#"sentinel "${OTHER}" #; --flag"#.into()),
            "EMPTY" => Ok(String::new()),
            "ABSENT" => missing(name),
            _ => panic!("unexpected lookup {name}"),
        }
    })?;
    assert_eq!(config.model, "model-x");
    let hook = &config.hooks.pre_turn[0];
    assert_eq!(hook.command, "child");
    assert_eq!(
        hook.args,
        [
            r#"one=sentinel "${OTHER}" #; --flag"#,
            "${SHOWN}",
            "${",
            "",
            "a b"
        ]
    );
    assert_eq!(config.mcp["child"].args[0], &hook.args[0][4..]);
    assert_eq!(config.mcp["child"].env["KEY"], "a different default");
    assert_eq!(names.borrow().len(), 5);
    assert_eq!(
        config,
        capture
            .clone()
            .finalize_using(&ProjectPreferences::default(), &|_| panic!("second read"))?
    );
    let rendered = format!("{capture:?} {}", capture.snapshot_toml()?);
    assert!(!rendered.contains("sentinel"));
    assert!(rendered.contains("${ID}"));
    Ok(())
}

#[test]
fn review_binds_written_model_references_and_precedes_lookup() -> Result<()> {
    let capture = |s| snapshot("", s, "", InvocationOverrides::default());
    let source = r#"model = "${TEAM_MODEL}"
effort = "${DEPTH:-low}"
[codex_deliberation]
model = "${DELIBERATE:-other}"
[codex_parts.ifs.guard]
model = "${GUARD:-safety}"
"#;
    let written = capture(source)?;
    let claims = written.manifest().claims();
    assert_eq!(claims.len(), 4);
    assert!(
        claims
            .iter()
            .all(|c| c.category() == AuthorityClaimCategory::ModelEnvironment)
    );
    assert!(
        claims
            .iter()
            .any(|c| c.display().as_str().contains("TEAM_MODEL"))
    );
    assert_ne!(
        written.manifest().full_digest(),
        capture("")?.manifest().full_digest()
    );
    let blocked = &|_: &str| panic!("unauthorized lookup");
    assert!(
        written
            .finalize_using(&Default::default(), blocked)
            .is_err()
    );
    let inspected = written.clone().for_command(BTreeSet::new());
    inspected.finalize_using(&Default::default(), blocked)?;
    assert!(written.snapshot_toml()?.contains("${TEAM_MODEL}"));
    let approved = written.for_command([AuthorityClaimCategory::ModelEnvironment].into());
    let config = approved.finalize_using(&Default::default(), &|name| match name {
        "TEAM_MODEL" => Ok("approved".into()),
        _ => missing(name),
    })?;
    assert_eq!(config.model, "approved");
    assert_eq!(config.effort.as_deref(), Some("low"));
    assert_eq!(config.codex_deliberation.unwrap().model, "other");
    assert_eq!(config.codex_parts[&Mode::Ifs]["guard"].model, "safety");
    Ok(())
}

#[test]
fn mixed_mcp_review_binds_the_callers_value_without_reading_the_project_model() -> Result<()> {
    let bind = |command: &str| -> Result<ConfigSnapshot> {
        let capture = snapshot(
            "mcp.shared.command='${KURU_SERVER}'",
            "model='${KURU_TEAM}'\nmcp.shared.args=['checkout']",
            "",
            Default::default(),
        )?;
        let _ = capture
            .references
            .selected("KURU_SERVER", &|_| Ok(command.into()))?;
        let bound = capture.bind_workspace_targets()?;
        assert!(bound.references.values[&key("KURU_TEAM")].get().is_none());
        Ok(bound)
    };
    let first = bind("first private binary")?;
    let second = bind("second private binary")?;
    let claim = |capture: &ConfigSnapshot| {
        let target = capture
            .manifest()
            .claims()
            .iter()
            .find(|claim| claim.category() == AuthorityClaimCategory::McpStdio)
            .unwrap();
        let label = target.display().as_str();
        assert!(label.contains("KURU_SERVER") && !label.contains("private binary"));
        target.digest()
    };
    assert_ne!(claim(&first), claim(&second));
    let scoped = first.for_command([AuthorityClaimCategory::McpStdio].into());
    let actual =
        scoped.finalize_using(&Default::default(), &|_| panic!("unexpected second lookup"))?;
    assert_eq!(
        actual.mcp["shared"].command.as_deref(),
        Some("first private binary")
    );
    Ok(())
}

#[test]
fn repository_commands_keep_literal_shell_syntax_without_a_lookup() -> Result<()> {
    let capture = snapshot(
        "",
        r#"
hooks.pre_turn=[{command='run',args=['echo $${HOME}']}]
mcp.tool={command='run',args=['$${VALUE}']}
lsp.rust={command='run',args=['$${ROOT}'],extensions=['rs']}
"#,
        "",
        Default::default(),
    )?;
    let blocked = &|_: &str| panic!("looked up a literal");
    assert!(
        capture
            .finalize_using(&Default::default(), blocked)
            .is_err()
    );
    let config = capture
        .for_command(
            [
                AuthorityClaimCategory::LifecycleHooks,
                AuthorityClaimCategory::McpStdio,
                AuthorityClaimCategory::LanguageServer,
            ]
            .into(),
        )
        .finalize_using(&Default::default(), blocked)?;
    assert_eq!(config.hooks.pre_turn[0].args, ["echo ${HOME}"]);
    assert_eq!(config.mcp["tool"].args, ["${VALUE}"]);
    assert_eq!(config.lsp["rust"].args, ["${ROOT}"]);
    assert!(
        snapshot(
            "",
            "mcp.tool.command='$${HOME}${EXEC}'",
            "",
            Default::default()
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn unrelated_edits_do_not_validate_placeholders_against_managed_locks() -> Result<()> {
    for (personal, managed) in [
        ("model='${MODEL}'", "constraints.model='fixed'"),
        (
            "[memory]\noffline=true\ncache_dir='${CACHE}'",
            "constraints.memory.offline=true",
        ),
    ] {
        let captured = snapshot(personal, "", managed, Default::default())?;
        captured.plan_choice(
            crate::ChoiceTarget::Local,
            None,
            &crate::ConfigChoice::Mode(crate::Mode::Ifs),
            &Default::default(),
        )?;
    }
    Ok(())
}

#[test]
fn rejects_unsupported_syntax_policy_references_and_repository_targets() {
    for bad in [
        "${}",
        "${1MODEL}",
        "${M-default}",
        "${V",
        "${M:-${OTHER}}",
        "${M:-bad${}",
    ] {
        let error = user(&format!("model = '{bad}'")).unwrap_err();
        assert!(format!("{error:#}").contains("$${"), "{error:#}");
    }
    for text in [
        r#"provider = "${PROVIDER}""#,
        r#"mcp.a.allow_tools = ["${GLOB}"]"#,
        r#"api_key_env = "${NAME}""#,
        r#"mcp."${SERVER}".command = "run""#,
        r#"mcp.s.header_env.X = "${SECRET}""#,
        r#"external_agent_headers.remote.X = "${SECRET}""#,
        r#"mcp.s.oauth.client_secret_env = "${SECRET}""#,
    ] {
        assert!(user(text).is_err(), "{text}");
    }
    assert!(snapshot("", "", "constraints.model='${CHOICE}'", Default::default()).is_err());
    for text in targets() {
        let err = snapshot("", text, "", Default::default()).unwrap_err();
        assert!(
            format!("{err:#}").contains("repository target"),
            "{text} {err:#}"
        );
    }
}

fn targets() -> [&'static str; 8] {
    [
        "memory.cache_dir='${VALUE}'",
        "api_base='${VALUE}'",
        "hooks.pre_turn=[{command='run',args=['${VALUE}']}]",
        "mcp.tool.command='${VALUE}'",
        "mcp.tool.args=['${VALUE}']",
        "mcp.tool.env.K='${VALUE}'",
        "lsp.rust.command='${VALUE}'",
        "external_agents.other='${VALUE}'",
    ]
}

#[test]
fn even_an_overridden_credential_name_protects_every_layer() {
    let flags = InvocationOverrides {
        typed_config: vec!["api_key_env='NEW'".into()],
        ..Default::default()
    };
    for text in targets()
        .into_iter()
        .chain(["model='${VALUE:-fallback}'", "effort='${VALUE}'"])
    {
        let error = snapshot(text, "api_key_env='VALUE'", "", flags.clone()).unwrap_err();
        assert!(
            error.to_string().contains("credential variable"),
            "{error:#}"
        );
    }
    for credential in [
        "mcp.a.header_env.X='VALUE'",
        "mcp.a.oauth.client_secret_env='VALUE'",
        "external_agent_headers.a.X='VALUE'",
    ] {
        assert!(snapshot(credential, "model='${VALUE}'", "", Default::default()).is_err());
    }
    assert!(user("model='${OPENAI_API_KEY}'").is_err());
}

#[test]
fn missing_aliases_do_not_disable_working_peers_or_read_disabled_settings() -> Result<()> {
    let capture = user(
        r#"
[mcp.off]
enabled = false
url = "${UNREAD}"
[mcp.missing]
command = "binary"
args = ["${UNSET}"]
[mcp.live]
url = "${LIVE:-https://example.invalid/mcp}"
[external_agents]
down = "${GONE}"
up = "${UP:-https://example.invalid/agent}"
[external_agent_headers.down]
X = "CREDENTIAL"
"#,
    )?;
    let status = capture
        .clone()
        .for_command([AuthorityClaimCategory::McpHttp].into())
        .finalize_using(&Default::default(), &|name| {
            assert_eq!(name, "LIVE");
            missing(name)
        })?;
    assert!(status.unavailable.mcp["off"].is_none());
    assert!(status.unavailable.mcp["missing"].is_some());
    let config = capture.finalize_using(&Default::default(), &|name| {
        assert_ne!(name, "UNREAD");
        missing(name)
    })?;
    assert_eq!(config.mcp.len(), 1);
    assert!(config.mcp.contains_key("live"));
    assert!(config.unavailable.mcp["off"].is_none());
    let error = config.unavailable.mcp["missing"].as_ref().unwrap();
    assert!(
        error.contains("personal.toml") && error.contains("UNSET"),
        "{error}"
    );
    assert_eq!(config.external_agents.len(), 1);
    assert!(config.external_agents.contains_key("up"));
    assert!(config.external_agent_headers.is_empty());
    assert!(
        config.unavailable.agents["down"]
            .as_ref()
            .unwrap()
            .contains("GONE")
    );
    Ok(())
}

#[test]
fn validates_effective_values_and_enforces_locks_without_echoing_them() -> Result<()> {
    for text in [
        "provider='responses'\napi_base='${VALUE}'",
        "memory.cache_dir='${VALUE}'",
        "mcp.a.url='${VALUE}'",
        "external_agents.a='${VALUE}'",
    ] {
        let error = user(text)?
            .finalize_using(&Default::default(), &|_| Ok("sentinel".into()))
            .unwrap_err();
        assert!(!format!("{error:#}").contains("sentinel"));
    }
    let capture = snapshot(
        "model='${CHOICE}'",
        "",
        "constraints.model='allowed'",
        Default::default(),
    )?;
    let err = capture
        .finalize_using(&Default::default(), &|_| Ok("sentinel".into()))
        .unwrap_err();
    assert!(
        err.to_string().contains("managed constraint") && !format!("{err:#}").contains("sentinel")
    );
    let hook = user("hooks.pre_turn=[{command='${UNSET}'}]")?;
    let err = hook
        .finalize_using(&Default::default(), &missing)
        .unwrap_err();
    assert!(err.to_string().contains("UNSET") && err.to_string().contains("personal.toml"));
    assert!(hook.snapshot_toml().is_ok());
    Ok(())
}

#[test]
fn an_explicit_reference_keeps_effort_only_for_the_matching_saved_choice() -> Result<()> {
    let mut preferences = ProjectPreferences::default();
    preferences.providers.insert(
        "codex".into(),
        ModelPreference {
            model: "same".into(),
            effort: Some("low".into()),
        },
    );
    for selected in ["same", "other"] {
        let flags = InvocationOverrides {
            model: Some("${SELECTED}".into()),
            ..Default::default()
        };
        let capture = snapshot("", "", "", flags)?;
        let config = capture.finalize_using(&preferences, &|_| Ok(selected.into()))?;
        assert_eq!(config.model, selected);
        assert_eq!(
            config.effort.as_deref(),
            (selected == "same").then_some("low")
        );
    }
    let capture = user("model='${HIDDEN}'")?;
    preferences.providers.get_mut("codex").unwrap().model = "${NOT_A_REFERENCE}".into();
    let config = capture.finalize_using(&preferences, &|_| panic!("read a stored preference"))?;
    assert_eq!(config.model, "${NOT_A_REFERENCE}");
    Ok(())
}

#[test]
fn locks_apply_on_use_without_borrowing_a_default_during_inspection() -> Result<()> {
    let capture = snapshot(
        "model='${MODEL}'\nprovider='responses'\napi_base='${ENDPOINT}'",
        "",
        "constraints.model='fixed'\nconstraints.api_base='https://service.example'",
        Default::default(),
    )?;
    let inspection = capture.clone().for_command(BTreeSet::new());
    inspection.finalize_using(&Default::default(), &|_| {
        panic!("inspection read a variable")
    })?;
    let route = capture
        .clone()
        .for_command([AuthorityClaimCategory::ResponsesRoute].into());
    let config = route.finalize_using(&Default::default(), &|name| {
        assert_eq!(name, "ENDPOINT");
        Ok("https://service.example".into())
    })?;
    assert_eq!(config.api_base, "https://service.example");
    assert!(
        capture
            .finalize_using(&Default::default(), &|name| {
                assert_eq!(name, "MODEL");
                Ok("other".into())
            })
            .is_err()
    );
    Ok(())
}

#[test]
fn bad_or_oversized_values_are_refused_without_exposing_text() -> Result<()> {
    for value in [
        "a".repeat(MAX_FILE_BYTES + 1),
        "b".repeat(MAX_FILE_BYTES / 2 + 1),
    ] {
        let error = user("model='${PART}${PART}'")?
            .finalize_using(&Default::default(), &|_| Ok(value.clone()))
            .unwrap_err();
        assert!(error.to_string().len() < 512);
    }
    let error = user("model='${ITEM}'")?
        .finalize_using(&Default::default(), &|_| {
            Err(VarError::NotUnicode("hidden-sentinel".into()))
        })
        .unwrap_err();
    assert!(error.to_string().contains("ITEM"));
    assert!(!format!("{error:#}").contains("hidden-sentinel"));
    let literal = user("memory.offline=true")?;
    assert!(literal.memory_config()?.offline);
    Ok(())
}
