use super::*;

const TWO: &str = r#"
provider="east"
api_base="https://legacy.example/v1"
api_key_env="LEGACY_KEY"
[providers.east]
protocol="responses"
api_base="${EAST}"
api_key_env="EAST_KEY"
[providers.west]
protocol="responses"
api_base="${WEST}"
api_key_env="WEST_KEY"
"#;

fn assignments(items: &[&str]) -> InvocationOverrides {
    InvocationOverrides {
        typed_config: items.iter().copied().map(String::from).collect(),
        ..Default::default()
    }
}

#[test]
fn only_the_selected_name_supplies_the_route_and_saved_model() -> Result<()> {
    let mut preferences = ProjectPreferences::default();
    for name in ["east", "west", "responses"] {
        preferences.providers.insert(
            name.to_owned(),
            ModelPreference {
                model: format!("{name}-model"),
                effort: Some(format!("{name}-effort")),
            },
        );
    }
    for (expected, flags) in [
        ("east", Default::default()),
        ("west", assignments(&["provider='west'"])),
        (
            "east",
            InvocationOverrides {
                provider: Some("east".into()),
                ..assignments(&["provider='west'"])
            },
        ),
    ] {
        let written = snapshot(TWO, "", "", flags)?;
        assert!(written.other_providers_configured());
        let inspection = written.clone().for_command(BTreeSet::new());
        let inactive =
            inspection.finalize_using(&preferences, &|_| panic!("read on inspection"))?;
        assert!(inactive.provider_route().is_err());
        let config = written
            .for_command([AuthorityClaimCategory::ResponsesRoute].into())
            .finalize_using(&preferences, &|name| {
                assert_eq!(name, expected.to_ascii_uppercase());
                Ok(format!("https://{expected}.example/v1"))
            })?;
        assert_eq!(config.providers.len(), 1);
        assert!(!config.api_base.contains("legacy"));
        assert_ne!(config.api_key_env, "LEGACY_KEY");
        assert_eq!(config.provider, expected);
        assert_eq!(config.model, format!("{expected}-model"));
        assert_eq!(config.effort, Some(format!("{expected}-effort")));
        let route = config.provider_route()?;
        let ProviderRoute::Responses {
            api_base,
            api_key_env,
        } = route
        else {
            panic!()
        };
        assert_eq!(api_base, format!("https://{expected}.example/v1"));
        assert_eq!(
            api_key_env,
            format!("{}_KEY", expected.to_ascii_uppercase())
        );
        assert_eq!(route.model_route(), crate::ModelRoute::CustomResponses);
    }
    Ok(())
}

#[test]
fn a_mixed_connection_binds_only_its_effective_target() -> Result<()> {
    let capture = |base: &str| -> Result<ConfigSnapshot> {
        let written = snapshot(
            TWO,
            "providers.east.api_key_env='PROJECT_KEY'",
            "",
            Default::default(),
        )?;
        let _ = written.references.selected("EAST", &|_| Ok(base.into()))?;
        let bound = written.bind_workspace_targets()?;
        assert!(bound.references.values[&key("WEST")].get().is_none());
        Ok(bound)
    };
    let claim = |snapshot: &ConfigSnapshot| {
        snapshot
            .manifest()
            .claims()
            .iter()
            .find(|claim| claim.category() == AuthorityClaimCategory::ResponsesRoute)
            .map(AuthorityClaim::digest)
    };
    let first = capture("https://a.example")?;
    assert!(claim(&first).is_some());
    assert_ne!(claim(&first), claim(&capture("https://b.example")?));
    let config = first.finalize_using(&Default::default(), &|_| panic!("read twice"))?;
    assert_eq!(config.provider_route()?.api_key_env(), Some("PROJECT_KEY"));
    let inactive = snapshot(
        TWO,
        "providers.west.api_key_env='OTHER_KEY'",
        "",
        Default::default(),
    )?;
    assert_eq!(claim(&inactive), None);
    let shadowed = snapshot(
        TWO,
        "providers.east.api_key_env='PROJECT_KEY'",
        "",
        assignments(&["providers.east.api_key_env='LOCAL_KEY'"]),
    )?;
    assert_eq!(claim(&shadowed), None);
    Ok(())
}

#[test]
fn builtin_spellings_respect_layer_order_and_constraints() -> Result<()> {
    for field in ["api_base", "api_key_env"] {
        let (early, late) = if field == "api_base" {
            ("https://early.example", "https://late.example")
        } else {
            ("EARLY_KEY", "LATE_KEY")
        };
        let top = format!("{field}='{early}'");
        let nested = format!("providers.responses.{field}='{late}'");
        for (first, second) in [(&top, &nested), (&nested, &top)] {
            let built = snapshot("provider='responses'", first, "", assignments(&[second]))?;
            let actual = built.responses_route()?.unwrap();
            let expected = if second == &nested { late } else { early };
            assert_eq!(
                if field == "api_base" {
                    actual.api_base()
                } else {
                    actual.api_key_env()
                },
                expected
            );
            let error = snapshot(
                second,
                "",
                &format!("constraints.{first}"),
                Default::default(),
            )
            .unwrap_err();
            assert!(
                format!("{error:#}").contains(&format!("at {field}")),
                "{error:#}"
            );
        }
        for error in [
            user(&format!("{top}\n{nested}")).unwrap_err(),
            snapshot("", "", "", assignments(&[&top, &nested])).unwrap_err(),
        ] {
            assert!(
                format!("{error:#}").contains(&format!("{field} and providers.responses.{field}"))
            );
        }
    }
    Ok(())
}

#[test]
fn managed_named_locks_apply_after_authorized_expansion() -> Result<()> {
    let constraint = "constraints.providers.east.api_base='https://one.example'";
    let written = snapshot(TWO, "", constraint, Default::default())?;
    written
        .clone()
        .for_command(BTreeSet::new())
        .finalize_using(&Default::default(), &|_| panic!("read on inspection"))?;
    let error = written
        .finalize_using(&Default::default(), &|_| Ok("https://other.example".into()))
        .unwrap_err();
    assert!(format!("{error:#}").contains("at providers.east.api_base"));
    let written = snapshot(TWO, "", constraint, Default::default())?;
    written.finalize_using(&Default::default(), &|_| Ok("https://one.example".into()))?;
    let error = snapshot(
        TWO,
        "",
        "constraints.providers.east.api_key_env='ONLY_THIS'",
        Default::default(),
    )
    .unwrap_err();
    assert!(format!("{error:#}").contains("at providers.east.api_key_env"));
    let dormant = snapshot(
        TWO,
        "",
        "constraints.providers.west.api_base='https://west.example'",
        Default::default(),
    )?;
    dormant.finalize_using(&Default::default(), &|name| {
        assert_eq!(name, "EAST");
        Ok("https://east.example".into())
    })?;
    Ok(())
}

#[test]
fn dormant_connection_errors_identify_the_section_without_echoing_values() {
    for bad in [
        "unknown='bad-value'",
        "api_base='ftp://bad-value'",
        "api_key_env='bad-value'",
        "api_base='${bad-value}'",
        "protocol='bad-value'",
    ] {
        let error = snapshot(
            &format!("providers.other.{bad}"),
            "",
            "",
            assignments(&["providers.other.api_base='https://a.example'"]),
        )
        .unwrap_err();
        let diagnostic = format!("{error:#}");
        assert!(diagnostic.contains("providers.other"), "{diagnostic}");
        assert!(!diagnostic.contains("bad-value"), "{diagnostic}");
    }
    for target in ["${EAST_KEY}", "${WEST_KEY}", "${LEGACY_KEY}"] {
        assert!(user(&TWO.replace("${WEST}", target)).is_err());
    }
    assert!(
        snapshot(
            TWO,
            "providers.east.api_base='${REPO}'",
            "",
            Default::default()
        )
        .is_err()
    );
}

#[test]
fn snapshot_and_terminal_redact_origins_without_expanding_them() -> Result<()> {
    let written = snapshot(
        TWO,
        "",
        "",
        assignments(&[
            "providers.east.api_base='https://east.example?token=HIDE&region=eu'",
            "providers.west.api_base='${SITE}?password=HIDE'",
            "providers.url={protocol='responses',api_base='https://name.example?access_token=HIDE',api_key_env='OTHER'}",
            "providers.token={protocol='responses',api_base='https://name.example?key=HIDE',api_key_env='MORE'}",
        ]),
    )?;
    let text = written.snapshot_toml()?;
    let projection = written.display_projection(&Default::default(), Default::default())?;
    assert!(!text.contains("HIDE"));
    assert!(!format!("{projection:?}").contains("HIDE"));
    let base = projection
        .rows
        .iter()
        .find(|row| row.path == "providers.east.api_base")
        .unwrap();
    assert_eq!(base.source, "command line");
    assert!(base.value.contains("east.example") && base.value.contains("region=eu"));
    let key = projection
        .rows
        .iter()
        .find(|row| row.path == "providers.east.api_key_env")
        .unwrap();
    assert_eq!(key.value, "EAST_KEY");
    assert!(key.source.ends_with("personal.toml"));
    Ok(())
}

#[test]
fn selected_provider_stays_visible_when_the_settings_view_is_full() -> Result<()> {
    let capture = snapshot(TWO, "", "", assignments(&["provider='west'"]))?;
    let display = capture.display_projection(
        &Default::default(),
        ConfigDisplayBounds {
            max_rows: 4,
            ..Default::default()
        },
    )?;
    assert!(display.omitted_rows > 0);
    for field in [
        "provider",
        "providers.west.api_base",
        "providers.west.api_key_env",
        "providers.west.protocol",
    ] {
        assert!(display.rows.iter().any(|row| row.path == field), "{field}");
    }
    assert!(
        snapshot(
            TWO,
            "",
            "",
            assignments(&[
                "providers.west.api_base='ftp://bad.example'",
                "providers.west.api_base='https://later.example'"
            ])
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn a_saved_choice_is_planned_against_the_whole_catalog() -> Result<()> {
    let plan = |user: &str, managed: &str| {
        snapshot(user, "", managed, Default::default())?.plan_choice(
            ChoiceTarget::Local,
            None,
            &ConfigChoice::Model("chosen".into()),
            &Default::default(),
        )
    };
    // The selected endpoint stays unread, and an unselected or built-in
    // connection still answers to its lock.
    for (user, managed) in [
        (TWO, ""),
        (
            TWO,
            "constraints.providers.west.api_base='https://west.example'",
        ),
        (
            TWO.replace("${WEST}", "https://west.example").as_str(),
            "constraints.providers.west.api_base='https://west.example'",
        ),
        (
            "provider='codex'\napi_base='https://corporate.example/v1'",
            "constraints.api_base='https://corporate.example/v1'",
        ),
        (
            "provider='codex'\napi_key_env='CORPORATE_KEY'",
            "constraints.providers.responses.api_key_env='CORPORATE_KEY'",
        ),
    ] {
        let edit = plan(user, managed).with_context(|| format!("{user}\n{managed}"))?;
        assert_eq!(edit.contents, "model = \"chosen\"\n");
    }
    let error = plan(TWO, "constraints.model='required'")
        .map(|_| ())
        .unwrap_err();
    assert!(format!("{error:#}").contains("at model"), "{error:#}");
    Ok(())
}

#[test]
fn a_lock_on_the_fixed_builtin_protocol_needs_no_matching_section() -> Result<()> {
    for user in [
        "",
        "provider='responses'",
        "providers.responses.protocol='responses'",
    ] {
        let config = snapshot(
            user,
            "",
            "constraints.providers.responses.protocol='responses'",
            Default::default(),
        )
        .with_context(|| user.to_owned())?
        .finalize(&Default::default())?;
        assert_eq!(config.api_base, OPENAI_API_BASE);
    }
    Ok(())
}

#[test]
fn catalog_facts_follow_the_protocol_and_endpoint_instead_of_the_name() -> Result<()> {
    use crate::ModelRoute;
    let named = |base: &str| {
        format!(
            "provider='mine'\n[providers.mine]\nprotocol='responses'\napi_base='{base}'\napi_key_env='MY_KEY'"
        )
    };
    for (text, expected) in [
        (String::new(), ModelRoute::CodexSubscription),
        ("provider='demo'".into(), ModelRoute::Demo),
        ("provider='responses'".into(), ModelRoute::OpenAiResponses),
        (
            "provider='responses'\napi_base='https://proxy.example/v1'".into(),
            ModelRoute::CustomResponses,
        ),
        (
            named("https://api.openai.com/v1/"),
            ModelRoute::OpenAiResponses,
        ),
        (
            named("https://api.openai.com/v2"),
            ModelRoute::CustomResponses,
        ),
    ] {
        let config = user(&text)?.finalize(&Default::default())?;
        assert_eq!(config.provider_route()?.model_route(), expected, "{text}");
    }
    Ok(())
}

#[test]
fn chat_routes_are_reviewed_without_activating_another_protocol() -> Result<()> {
    use AuthorityClaimCategory as Claim;
    let personal = TWO
        .replace("protocol=\"responses\"", "protocol=\"chat-completions\"")
        .replace("api_key_env=\"EAST_KEY\"", "");
    let selected = snapshot(&personal, "provider='east'", "", Default::default())?;
    let _ = selected
        .references
        .selected("EAST", &|_| Ok("http://127.0.0.1:8765/v1".into()))?;
    let checked = selected.bind_workspace_targets()?;
    let claim = checked
        .manifest()
        .claims()
        .iter()
        .find(|claim| claim.category() == Claim::ProviderConnection)
        .context("keyless endpoint needs review")?;
    assert!(checked.references.values[&key("WEST")].get().is_none());
    assert!(checked.responses_route()?.is_none());
    let unselected = checked.clone().for_command([Claim::ResponsesRoute].into());
    assert!(unselected.api_route()?.is_none());
    let selected = checked
        .clone()
        .for_command([Claim::ProviderConnection].into());
    let route = selected.api_route()?.unwrap();
    assert_eq!(route.protocol(), ProviderProtocol::ChatCompletions);
    assert_eq!(route.api_base(), "http://127.0.0.1:8765/v1");
    assert_eq!(route.api_key_env(), None);
    let resolved = selected.finalize_using(&Default::default(), &|_| panic!("re-read"))?;
    assert_eq!(resolved.provider_route()?.api_key_env(), None);
    assert_eq!(
        resolved.provider_route()?.model_route(),
        crate::ModelRoute::ChatCompletions
    );
    let other = snapshot(
        &personal,
        "provider='east'\nproviders.east.api_key_env='PROJECT_KEY'",
        "",
        Default::default(),
    )?;
    assert_ne!(
        claim.digest(),
        other
            .manifest()
            .claims()
            .iter()
            .find(|claim| claim.category() == Claim::ProviderConnection)
            .unwrap()
            .digest()
    );
    let selected = user(
        "provider='chat'\n[providers.chat]\nprotocol='chat-completions'\napi_base='${UNREAD}'",
    )?;
    assert!(selected.responses_route()?.is_none());
    assert!(
        selected
            .references
            .values
            .get(&key("UNREAD"))
            .is_none_or(|entry| entry.get().is_none())
    );
    Ok(())
}

#[test]
fn managed_chat_connection_retains_its_explicit_target_and_protocol() -> Result<()> {
    let personal = "provider='chat'\n[providers.chat]\nprotocol='chat-completions'\napi_base='https://one.example/v1'\napi_key_env='ONE_KEY'";
    for (field, expected, changed) in [
        (
            "api_base",
            "https://one.example/v1",
            "https://two.example/v1",
        ),
        ("api_key_env", "ONE_KEY", "TWO_KEY"),
        ("protocol", "chat-completions", "responses"),
    ] {
        let policy = format!("constraints.providers.chat.{field}='{expected}'");
        let patch = format!("providers.chat.{field}='{changed}'");
        let checked = snapshot(personal, "", &policy, Default::default())?;
        assert_eq!(checked.api_route()?.unwrap().api_key_env(), Some("ONE_KEY"));
        let result = snapshot(personal, "", &policy, assignments(&[&patch]))
            .and_then(|snapshot| snapshot.api_route());
        assert!(result.is_err(), "{field}");
    }
    Ok(())
}

#[test]
fn a_key_pool_has_one_source_and_every_member_stays_literal() -> Result<()> {
    let legacy = "provider='responses'\nproviders.responses.api_key_pool=['PRIMARY','SPARE']";
    let capture = snapshot(legacy, "", "", Default::default())?;
    assert!(!capture.snapshot_toml()?.contains("api_key_env"));
    let config = capture.finalize_using(&ProjectPreferences::default(), &|_| {
        panic!("credential lookup")
    })?;
    assert_eq!(config.provider_route()?.api_key_env(), Some("PRIMARY"));
    assert_eq!(config.provider_key_pool(), ["PRIMARY", "SPARE"]);
    for locked in [
        "constraints.api_key_env='OPENAI_API_KEY'",
        "constraints.providers.responses.api_key_pool=['PRIMARY','OTHER']",
    ] {
        assert!(snapshot(legacy, "", locked, Default::default()).is_err());
    }
    let updated = "providers.responses.api_key_pool=['NEW','OLD']";
    let changed = snapshot(legacy, "", "", assignments(&[updated]))?;
    let route = changed.api_route()?.unwrap();
    assert_eq!(route.api_key_env(), Some("NEW"));
    assert_eq!(
        changed
            .finalize(&ProjectPreferences::default())?
            .provider_key_pool(),
        ["NEW", "OLD"]
    );
    assert!(snapshot(legacy, "api_key_env='OTHER'", "", Default::default()).is_err());
    assert!(snapshot(legacy, "model='${SPARE}'", "", Default::default()).is_err());
    let named = TWO.replace("api_key_env=\"EAST_KEY\"", "api_key_pool=['P','R']");
    assert!(
        snapshot(
            &named,
            "providers.east.api_key_env='ALSO'",
            "",
            Default::default()
        )
        .is_err()
    );
    assert!(snapshot(&named, "model='${R}'", "", Default::default()).is_err());
    Ok(())
}

#[test]
fn a_pool_reviews_every_ordered_member_while_dormant_keys_stay_unused() -> Result<()> {
    let personal = TWO.replace("api_key_env=\"EAST_KEY\"", "");
    let claim = |keys: &str| -> Result<_> {
        let written = snapshot(
            &personal,
            &format!("providers.east.api_key_pool={keys}"),
            "",
            Default::default(),
        )?;
        let _ = written
            .references
            .selected("EAST", &|_| Ok("https://service.example/v1".into()))?;
        let bound = written.bind_workspace_targets()?;
        assert!(bound.references.values[&key("WEST")].get().is_none());
        Ok(bound
            .manifest()
            .claims()
            .iter()
            .find(|claim| claim.category() == AuthorityClaimCategory::ResponsesRoute)
            .unwrap()
            .digest())
    };
    let approved = claim("['P','R','S']")?;
    assert_ne!(approved, claim("['P','R','Q']")?);
    assert_ne!(approved, claim("['P','S','R']")?);
    Ok(())
}

#[test]
fn part_models_keep_managed_constraints_from_both_sections() -> Result<()> {
    let config = snapshot(
        "[codex_parts.ifs.id]\nmodel='locked'\n[part_models.ifs.id]\nprovider='demo'\nmodel='other'",
        "",
        "constraints.codex_parts.ifs.id.model='locked'\n[constraints.part_models.ifs.id]\nprovider='demo'\nmodel='other'",
        Default::default(),
    )?
    .finalize(&Default::default())?;
    for model in ["other", "locked"] {
        let choice = crate::ModelPreference {
            model: model.into(),
            effort: None,
        };
        assert!(
            config
                .model_settings
                .check_assignment(Mode::Ifs, "id", None, "demo", &choice)
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn part_models_bind_only_authorized_secondary_endpoints() -> Result<()> {
    use AuthorityClaimCategory as Claim;
    let capture = |base: &str| -> Result<ConfigSnapshot> {
        let written = snapshot(
            TWO,
            "[part_models.ifs.Reader]\nprovider='west'\nmodel='${READ_MODEL}'",
            "",
            Default::default(),
        )?;
        let _ = written.references.selected("WEST", &|_| Ok(base.into()))?;
        let bound = written.bind_workspace_targets()?;
        assert!(bound.references.values[&key("READ_MODEL")].get().is_none());
        assert!(bound.references.values[&key("EAST")].get().is_none());
        Ok(bound)
    };
    let first = capture("https://one.example")?;
    assert_ne!(
        first.manifest().full_digest(),
        capture("https://two.example")?.manifest().full_digest()
    );
    assert!(
        first
            .manifest()
            .claims()
            .iter()
            .any(|c| c.category() == Claim::ProviderRouting)
    );
    let inactive = first
        .clone()
        .for_command([Claim::ResponsesRoute].into())
        .finalize_using(&Default::default(), &|name| {
            assert_eq!(name, "EAST");
            Ok("https://east.example".into())
        })?;
    assert_eq!(inactive.providers.len(), 1);
    assert!(inactive.part_models.is_empty());
    let selected = first
        .for_command(
            [
                Claim::ResponsesRoute,
                Claim::ModelEnvironment,
                Claim::ProviderRouting,
            ]
            .into(),
        )
        .finalize_using(&Default::default(), &|name| {
            assert_eq!(name, "READ_MODEL");
            Ok("r".into())
        })?;
    assert_eq!(selected.providers.len(), 2);
    assert_eq!(
        selected.provider_route_for("west")?.api(),
        Some((ProviderProtocol::Responses, "https://one.example"))
    );
    assert_eq!(selected.part_models[&Mode::Ifs]["Reader"].choice.model, "r");
    Ok(())
}

#[test]
fn provider_chain_identifies_openai_by_destination_and_names_bad_entries() -> Result<()> {
    let pair = "provider_chain=[{provider='codex',model='a'},{provider='mirror',model='b'}]";
    let unknown = user(pair).err().unwrap().to_string();
    assert!(unknown.contains("entry 2 (mirror)"), "{unknown}");
    assert!(user(&pair.replace("mirror", "responses")).is_err());
    for protocol in ["responses", "chat-completions"] {
        let section = |host: &str| {
            format!(
                "{pair}\n[providers.mirror]\nprotocol='{protocol}'\napi_key_env='MIRROR_KEY'\napi_base='https://{host}/v1/private_path'"
            )
        };
        for host in [
            "api.openai.com",
            "API.OpenAI.com.:443",
            "eu.api.openai.com",
            "api%2Eopenai.com",
        ] {
            let error = user(&section(host)).err().unwrap().to_string();
            assert!(
                error.contains("entry 2 (mirror)")
                    && error.contains("OpenAI")
                    && !error.contains("private_path"),
                "{error}"
            );
        }
        user(&section("api.openai.com.example"))?;
    }
    Ok(())
}

#[test]
fn provider_chain_checks_expanded_targets_after_authority_and_binds_order() -> Result<()> {
    use AuthorityClaimCategory as Claim;
    let chain = "provider_chain=[{provider='codex',model='a'},{provider='west',model='${CHOICE}'}]";
    let capture = |choices: &str, target: &str| -> Result<ConfigSnapshot> {
        let snapshot = snapshot(TWO, choices, "", Default::default())?;
        assert!(snapshot.references.values[&key("WEST")].get().is_none());
        let _ = snapshot
            .references
            .selected("WEST", &|_| Ok(target.into()))?;
        let bound = snapshot.bind_workspace_targets()?;
        assert!(bound.references.values[&key("CHOICE")].get().is_none());
        assert!(
            bound
                .manifest()
                .claims()
                .iter()
                .any(|c| c.category() == Claim::ModelEnvironment)
        );
        assert!(
            bound
                .manifest()
                .claims()
                .iter()
                .any(|c| c.category() == Claim::ProviderRouting)
        );
        Ok(bound)
    };
    // A non-actor command cannot expand an inactive endpoint or
    // accidentally interpret its absence as the default OpenAI API.
    let unselected = snapshot(
        "api_base='${CUSTOM}'",
        "provider_chain=[{provider='codex',model='a'},{provider='responses',model='b'}]",
        "",
        Default::default(),
    )?
    .for_command(BTreeSet::new())
    .finalize_using(&Default::default(), &|_| panic!("read on inspection"))?;
    assert!(unselected.provider_chain.is_none());
    let target = "https://api.openai.com/private-expanded";
    let first = capture(chain, target)?;
    let alternative = capture(chain, "https://ok.example/v1")?;
    let swapped = capture(
        "provider_chain=[{provider='west',model='${CHOICE}'},{provider='codex',model='a'}]",
        target,
    )?;
    assert_ne!(
        first.manifest().full_digest(),
        swapped.manifest().full_digest()
    );
    assert_ne!(
        first.manifest().full_digest(),
        alternative.manifest().full_digest()
    );
    let inactive = first
        .clone()
        .for_command([Claim::ResponsesRoute].into())
        .finalize_using(&Default::default(), &|name| {
            assert_eq!(name, "EAST");
            Ok("https://east.example".into())
        })?;
    assert!(inactive.provider_chain.is_none());
    let resolve = |written: ConfigSnapshot| {
        written
            .for_command(
                [
                    Claim::ProviderRouting,
                    Claim::ResponsesRoute,
                    Claim::ModelEnvironment,
                ]
                .into(),
            )
            .finalize_using(&Default::default(), &|name| match name {
                "CHOICE" => Ok("alternate".into()),
                "EAST" => Ok("https://east.example".into()),
                name => panic!("unexpected reference to {name}"),
            })
    };
    let error = resolve(first).unwrap_err().to_string();
    assert!(
        error.contains("entry 2 (west)") && !error.contains("private-expanded"),
        "{error}"
    );
    let config = resolve(alternative)?;
    assert_eq!(
        config.assigned_providers(),
        BTreeSet::from(["codex", "west"])
    );
    assert_eq!(config.provider_chain.unwrap()[1].choice.model, "alternate");
    Ok(())
}

#[test]
fn messages_routes_bind_the_selected_endpoint_key_and_model() -> Result<()> {
    use AuthorityClaimCategory as Claim;
    let defaults = snapshot(
        "api_base='https://legacy.example'\napi_key_env='LEGACY_KEY'",
        "provider='anthropic'",
        "",
        Default::default(),
    )?
    .bind_workspace_targets()?;
    let route = defaults.api_route()?.unwrap();
    assert_eq!(route.protocol(), ProviderProtocol::Messages);
    assert_eq!(route.api_base(), "https://api.anthropic.com/v1");
    assert_eq!(route.api_key_env(), Some("ANTHROPIC_API_KEY"));
    assert!(defaults.responses_route()?.is_none());
    assert!(
        defaults
            .clone()
            .for_command([Claim::ResponsesRoute].into())
            .api_route()?
            .is_none()
    );
    let digest = |snapshot: &ConfigSnapshot| {
        snapshot
            .manifest()
            .claims()
            .iter()
            .find(|claim| claim.category() == Claim::ProviderConnection)
            .expect("no Messages claim")
            .digest()
            .to_owned()
    };
    let personal = r#"
[providers.anthropic]
api_base="${TARGET}"
api_key_env="OWN_KEY"
[providers.other]
protocol="messages"
api_base="https://alt.example/v1"
api_key_env="SECOND_KEY"
"#;
    let original = snapshot(personal, "provider='anthropic'", "", Default::default())?;
    let _ = original
        .references
        .selected("TARGET", &|_| Ok("https://approved.example/v1".into()))?;
    let bound = original.bind_workspace_targets()?;
    assert_ne!(digest(&defaults), digest(&bound));
    let mut preferences = ProjectPreferences::default();
    preferences.providers.insert(
        "anthropic".into(),
        ModelPreference {
            model: "chosen".into(),
            effort: Some("future".into()),
        },
    );
    let config = bound.finalize_using(&preferences, &|_| panic!("re-read"))?;
    assert_eq!(config.model, "chosen");
    assert_eq!(config.effort.as_deref(), Some("future"));
    assert_eq!(
        config.provider_route()?.model_route(),
        crate::ModelRoute::AnthropicMessages
    );
    assert_eq!(config.provider_route()?.api_key_env(), Some("OWN_KEY"));
    let route = bound.api_route()?.unwrap();
    assert_eq!(route.api_base(), "https://approved.example/v1");
    let other =
        snapshot(personal, "provider='other'", "", Default::default())?.bind_workspace_targets()?;
    let route = other.api_route()?.unwrap();
    assert_eq!(route.api_base(), "https://alt.example/v1");
    assert_eq!(route.api_key_env(), Some("SECOND_KEY"));
    assert!(other.references.values[&key("TARGET")].get().is_none());
    assert_eq!(
        other
            .finalize_using(&preferences, &|_| panic!("unselected lookup"))?
            .model,
        "auto"
    );
    for invalid in [
        "providers.anthropic.protocol='chat-completions'",
        "providers.anthropic.protocol='responses'",
        "providers.other.protocol='messages'\nproviders.other.api_base='https://other.example'",
        "model='${ANTHROPIC_API_KEY}'",
    ] {
        let result = snapshot(invalid, "", "", Default::default());
        let Err(error) = result else {
            panic!("accepted invalid Messages section")
        };
        if invalid.starts_with("providers.anthropic") {
            assert!(
                format!("{error:#}").contains("providers.anthropic"),
                "{error:#}"
            );
        }
    }
    Ok(())
}
