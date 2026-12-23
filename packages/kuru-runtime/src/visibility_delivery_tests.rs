use super::*;
use kuru_connectors::DemoProvider;
use kuru_core::visibility::{Source, VisibilityRule, VisibilityRules};

#[tokio::test]
async fn unknown_peer_and_name_refusals_match_while_known_blocked_routes_remain_truthful() {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir().unwrap();
        let memory = MemoryStore::temporary().await.unwrap();
        let mut profile = ModeProfile::builtin(Mode::Ifs);
        let ids = profile.roles.authored_order();
        let sender = &ids[0];
        let hidden = &ids[1];
        let known = &ids[2];
        let mut rules = [hidden, &ids[3], &ids[4]]
            .into_iter()
            .map(|id| VisibilityRule {
                id: format!("opaque-{id}"),
                actor: Some(sender.clone()),
                source: Source::Peer { id: id.clone() },
                from_turn: 0,
                until_turn: None,
            })
            .collect::<Vec<_>>();
        rules.push(VisibilityRule {
            id: "deny-delivery".into(),
            actor: Some(known.clone()),
            source: Source::Receive {
                sender: sender.clone(),
                flow: Flow::Mail,
            },
            from_turn: 0,
            until_turn: None,
        });
        profile.visibility = Arc::new(VisibilityRules { withhold: rules });
        let config = Config {
            mode: Mode::Ifs,
            provider: "demo".into(),
            model: "demo".into(),
            dream_on_exit: false,
            dream_every: 0,
            ..Config::default()
        };
        let mut harness = Harness::new_with_test_profile(
            config,
            project.path(),
            memory.clone(),
            Arc::new(DemoProvider),
            None,
            profile,
        )
        .await
        .unwrap();
        let relation = harness
            .relate(
                RelationshipKind::Alliance,
                vec![hidden.clone(), known.clone()],
            )
            .await
            .unwrap();
        assert_eq!(harness.resolve("Planner").unwrap(), *hidden);
        assert_eq!(
            harness.resolve_for_actor(sender, "manager").unwrap(),
            *known
        );
        let mut pending = BTreeMap::new();
        for target in [
            "absent",
            "Planner",
            hidden,
            "firefighter",
            &relation.id,
            known,
        ] {
            let call = ToolCall {
                id: "try-name".into(),
                name: "peer_send".into(),
                arguments: json!({"to":target,"message":"no mail"}),
            };
            let error = harness
                .cognitive_call(
                    sender,
                    &call,
                    &mut pending,
                    &CancellationToken::new(),
                    false,
                    None,
                )
                .await
                .unwrap_err();
            let expected = if target == known {
                "mode denied peer visibility".to_owned()
            } else {
                format!("identity '{target}' is unknown or ambiguous; use a part ID or unique name")
            };
            assert_eq!(error.to_string(), expected);
        }
        let forbidden = ToolCall {
            id: "relate-hidden".into(),
            name: "relate".into(),
            arguments: json!({"kind":"alliance","members":[sender,"Planner"]}),
        };
        let error = harness
            .cognitive_call(
                sender,
                &forbidden,
                &mut pending,
                &CancellationToken::new(),
                false,
                None,
            )
            .await
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            harness
                .resolve_for_actor(sender, "Planner")
                .unwrap_err()
                .to_string()
        );
        assert!(pending.is_empty());
        assert!(
            harness
                .trace()
                .iter()
                .all(|event| !matches!(event, Event::Peer { .. }))
        );
        harness.shutdown(false).await.unwrap();
        memory.close().await.unwrap();
    })
    .await;
}
