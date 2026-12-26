use super::{fixture_mode::*, *};
use crate::{Event, JoinCause, ParticipationNotice};
use kuru_connectors::{ProviderEvent, ProviderSink};
use kuru_core::{
    ModeProfile,
    arrangement::{Effect, Exchange, Observation, Party, Reason},
    participation::{Joins, Participation, ReturnRule, Scope, Shape},
};
use std::collections::BTreeSet;

fn notices(events: &[Event]) -> Vec<Observation> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Arrangement { actor, notice } => {
                assert_eq!(actor, "pool");
                Some(*notice)
            }
            _ => None,
        })
        .collect()
}

#[derive(Default)]
struct FailFirst {
    failed: AtomicBool,
    calls: Mutex<Vec<(String, bool)>>,
}

impl FailFirst {
    fn calls(&self) -> Vec<(String, bool)> {
        std::mem::take(&mut self.calls.lock().unwrap())
    }
}

#[async_trait]
impl Provider for FailFirst {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let id = actor(&request);
        let draft = drafting(&request);
        self.calls.lock().unwrap().push((id.to_owned(), draft));
        if draft && id == "a" && !self.failed.swap(true, Ordering::SeqCst) {
            anyhow::bail!("first draft unavailable");
        }
        sink.emit(ProviderEvent::Completed(answer("done"))).await
    }
}

fn order() -> (&'static str, Value) {
    (
        "layout.order",
        json!({"tiers":[{"unit":"a"},{"unit":"b"},{"unit":"c"}],"return_after":1}),
    )
}

#[tokio::test]
async fn only_the_failed_tier_falls_back_then_the_first_returns_after_resume() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root=tempfile::tempdir()?;
        let memory=MemoryStore::temporary().await?;
        let provider=Arc::new(FailFirst::default());
        let profile=profile(&[order()])?;
        let mut h=open(&root,&memory,profile.clone(),provider.clone(),None).await?;
        let first=h.run("ranked").await?;
        assert_eq!(first.speaker,"b");
        assert_eq!(provider.calls(), [("a".into(),true),("b".into(),true),("b".into(),false)]);
        assert_eq!(notices(&first.events),[
            Observation::Tier{tier:0,reason:Reason::First},
            Observation::Tier{tier:1,reason:Reason::Failed}
        ]);
        assert!(first.events.iter().any(|e| matches!(e,Event::Participation{actor,notice:ParticipationNotice::Joined(JoinCause::Fallback)} if actor=="b")));
        let id=h.session.id.clone();
        h.shutdown(false).await?;
        drop(h);
        let mut h=open(&root,&memory,profile,provider.clone(),Some(&id)).await?;
        let second=h.run("return").await?;
        assert_eq!(second.speaker,"a");
        assert_eq!(notices(&second.events),[Observation::Tier{tier:0,reason:Reason::Return}]);
        assert_eq!(provider.calls(),[("a".into(),true),("a".into(),false)]);

        let explicit=h.run_for("address",Some("c")).await?;
        assert_eq!(explicit.speaker,"c");
        assert!(notices(&explicit.events).is_empty());
        h.focus(None).await?;
        let retired=h.apply_dream(vec![DreamProposal::Retire{id:"a".into()}]).await?;
        assert_eq!(retired.accepted.len(),1,"{:?}",retired.rejected);
        let third=h.run("first is retired").await?;
        assert_eq!(third.speaker,"b");
        assert_eq!(notices(&third.events),[Observation::Tier{tier:1,reason:Reason::Unavailable}]);
        h.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    }).await
}

/// Fails the drafts of the named peers, so a tier can break after it took over.
#[derive(Default)]
struct FailNamed {
    failing: Mutex<BTreeSet<String>>,
    drafts: Mutex<Vec<String>>,
}

impl FailNamed {
    fn fail(&self, ids: &[&str]) {
        *self.failing.lock().unwrap() = ids.iter().map(|id| (*id).to_owned()).collect();
    }

    fn drafts(&self) -> Vec<String> {
        std::mem::take(&mut self.drafts.lock().unwrap())
    }
}

#[async_trait]
impl Provider for FailNamed {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        if drafting(&request) {
            let id = actor(&request).to_owned();
            self.drafts.lock().unwrap().push(id.clone());
            if self.failing.lock().unwrap().contains(&id) {
                anyhow::bail!("{id} is unavailable");
            }
        }
        sink.emit(ProviderEvent::Completed(answer("done"))).await
    }
}

#[tokio::test]
async fn a_failed_recovery_tier_returns_to_the_healthy_first_tier() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Arc::new(FailNamed::default());
        let policy = profile(&[
            ("facing.eligible", json!({"only":[{"id":"a"},{"id":"b"}]})),
            (
                "layout.order",
                json!({"tiers":[{"unit":"a"},{"unit":"b"}],"return_after":3}),
            ),
        ])?;
        let mut h = open(&root, &memory, policy, provider.clone(), None).await?;
        provider.fail(&["a"]);
        assert_eq!(h.run("a breaks").await?.speaker, "b");
        assert_eq!(provider.drafts(), ["a", "b"]);

        provider.fail(&["b"]);
        let back = h.run("b breaks").await?;
        assert_eq!(back.speaker, "a");
        assert_eq!(provider.drafts(), ["b", "a"]);
        assert_eq!(
            notices(&back.events),
            [
                Observation::Tier {
                    tier: 1,
                    reason: Reason::Recovering
                },
                Observation::Tier {
                    tier: 0,
                    reason: Reason::Failed
                }
            ]
        );

        // The first tier answered, so the next turn opens with it.
        provider.fail(&[]);
        let next = h.run("both work").await?;
        assert_eq!(next.speaker, "a");
        assert_eq!(provider.drafts(), ["a"]);

        // With both broken, each is asked once and the turn still ends.
        provider.fail(&["a", "b"]);
        assert!(h.run("neither works").await.is_err());
        assert_eq!(provider.drafts(), ["a", "b"]);
        h.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn lower_tiers_cannot_buy_extra_rounds_or_drafts() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let shape = Shape::Shortlist {
            k: 1.try_into()?,
            scope: Scope::Turn,
            returns: ReturnRule::Addressed,
            joins: Joins::Both,
        };
        let limit = (
            "flow.participation",
            json!(Participation {
                shape,
                change: None
            }),
        );
        for (rounds, policy) in [(1, profile(&[order()])?), (3, profile(&[order(), limit])?)] {
            let provider = Arc::new(FailFirst::default());
            let mut h = open(&root, &memory, policy, provider.clone(), None).await?;
            h.config.max_rounds = rounds;
            let err = h.run("bounded").await.unwrap_err();
            assert!(format!("{err:#}").contains("all peers failed"), "{err:#}");
            assert_eq!(provider.calls(), [("a".into(), true)]);
            h.shutdown(false).await?;
        }
        memory.close().await?;
        Ok(())
    })
    .await
}

fn level(value: f64) -> ToolCall {
    call(
        "state_report",
        json!({"activation":value,"note":"private report"}),
    )
}

fn exchanges() -> Arc<Fake> {
    Fake::new(|r| {
        if drafting(r) && current(r) == "send" {
            let (to, message) = match actor(r) {
                "a" => ("b", "sent-forward"),
                "b" => ("a", "sent-back"),
                _ => return answer("done"),
            };
            let mut calls = vec![call("peer_send", json!({"to":to,"message":message}))];
            if actor(r) == "a" {
                calls.push(level(0.8));
            }
            return answer("send").with_calls(calls);
        }
        answer("done")
    })
}

fn assert_delivery(provider: &Fake, forward: bool) {
    let requests = std::mem::take(&mut *provider.requests.lock().unwrap());
    let received = |id: &str, text: &str| {
        requests
            .iter()
            .any(|r| drafting(r) && actor(r) == id && current(r).contains(text))
    };
    assert!(received("a", "sent-back"));
    assert_eq!(received("b", "sent-forward"), forward);
}

fn boundary(strength: f64) -> Result<ModeProfile> {
    profile(&[
        ("layout.regions", json!({"front":["a","c"]})),
        (
            "layout.links",
            json!([{"from":{"region":"front"},"to":{"unit":"b"},
            "strength":strength,"effect":{"reach":{"distance":0.5}},
            "on_report":{"at_least":0.8,"by":0.25}}]),
        ),
    ])
}

#[tokio::test]
async fn standing_reach_changes_delivery_only_after_a_durable_report() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = exchanges();
        let token = CancellationToken::new();
        let mut h = open(&root, &memory, boundary(0.25)?, provider.clone(), None).await?;
        let mut stream = h.subscribe();
        let first = h.run_controlled("send", None, "one", &token).await?;
        assert_delivery(&provider, false);
        let expected = [
            Observation::Blocked { link: 0 },
            Observation::Strength {
                link: 0,
                strength: 0.5,
            },
        ];
        assert_eq!(notices(&first.events), expected);
        let mut live = Vec::new();
        while let Ok(event) = stream.try_recv() {
            live.push(event)
        }
        assert_eq!(notices(&live), expected);
        let session = h.session.id.clone();
        h.shutdown(false).await?;
        drop(h);

        let mut h = open(
            &root,
            &memory,
            boundary(0.25)?,
            provider.clone(),
            Some(&session),
        )
        .await?;
        let replay = h.run_controlled("send", None, "one", &token).await?;
        assert_eq!(notices(&replay.events), expected);
        assert!(provider.requests.lock().unwrap().is_empty());
        let next = h.run("send").await?;
        assert_delivery(&provider, true);
        assert_eq!(
            notices(&next.events),
            [Observation::Strength {
                link: 0,
                strength: 0.75
            }]
        );
        h.shutdown(false).await?;
        drop(h);

        let mut h = open(
            &root,
            &memory,
            boundary(0.5)?,
            provider.clone(),
            Some(&session),
        )
        .await?;
        let error = h.run("send").await.unwrap_err();
        assert!(
            format!("{error:#}").contains("another declaration"),
            "{error:#}"
        );
        assert!(provider.requests.lock().unwrap().is_empty());
        h.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_stronger_link_still_respects_the_recipient_grant() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use kuru_core::visibility::{Flow, Source, VisibilityRule, VisibilityRules};
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = exchanges();
        for allow in [true, false] {
            let mut policy = boundary(0.5)?;
            if !allow {
                policy.visibility = Arc::new(VisibilityRules {
                    withhold: vec![VisibilityRule {
                        id: "no-forward".into(),
                        actor: Some("b".into()),
                        source: Source::Receive {
                            sender: "a".into(),
                            flow: Flow::Mail,
                        },
                        from_turn: 0,
                        until_turn: None,
                    }],
                });
            }
            let mut h = open(&root, &memory, policy, provider.clone(), None).await?;
            let out = h.run("send").await?;
            assert_delivery(&provider, allow);
            assert_eq!(
                notices(&out.events),
                [Observation::Strength {
                    link: 0,
                    strength: 0.75
                }]
            );
            assert_eq!(
                out.events
                    .iter()
                    .any(|e| matches!(e,Event::Visibility{rule,..} if rule=="no-forward")),
                !allow
            );
            h.shutdown(false).await?;
        }
        memory.close().await?;
        Ok(())
    })
    .await
}

fn selection(events: &[Event]) -> Vec<(&str, Option<f64>)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::SpeakerSelection {
                actor, activation, ..
            } => Some((actor.as_str(), *activation)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn reciprocal_charges_apply_once_with_no_private_exchange_or_extra_dispatch() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let policy = profile(&[(
            "layout.links",
            json!([
                {"from":{"unit":"a"},"to":{"unit":"b"},"strength":1.0,"effect":"charge"},
                {"from":{"unit":"b"},"to":{"unit":"a"},"strength":0.5,"effect":"charge"}
            ]),
        )])?;
        let provider = Fake::new(|r| {
            if drafting(r) && current(r) == "report" {
                let value = match actor(r) {
                    "a" => 0.5,
                    "b" => 0.25,
                    _ => return answer("silent"),
                };
                return answer("ready").with_calls(vec![level(value)]);
            }
            answer("done")
        });
        let mut h = open(&root, &memory, policy, provider.clone(), None).await?;
        for _ in 0..2 {
            let out = h.run("report").await?;
            assert_eq!(out.speaker, "b");
            assert_eq!(selection(&out.events), [("b", Some(0.75))]);
            assert_eq!(
                notices(&out.events),
                [0, 1].map(|link| Observation::Coupled {
                    link,
                    effect: Effect::Charge,
                    affected: 1
                })
            );
            assert!(out.events.iter().all(|e| match e {
                Event::Peer { .. } => false,
                // The speaker receives its own contribution in this flow.
                Event::PeerWork { actor, route } =>
                    actor == "b"
                        && route.recipient == *actor
                        && route.movement == crate::WorkMovement::Contribution,
                _ => true,
            }));
            let requests = std::mem::take(&mut *provider.requests.lock().unwrap());
            assert_eq!(requests.len(), 6); // Three drafts, two tool results and one response.
        }
        let silent = h.run("no current reports").await?;
        assert!(notices(&silent.events).is_empty());
        assert_eq!(selection(&silent.events), [("a", None)]);
        h.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_part_that_may_not_speak_still_moves_the_part_it_is_linked_to() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let policy = profile(&[
            ("facing.eligible", json!({"only":[{"id":"b"},{"id":"c"}]})),
            ("facing.history", json!({"turns":2,"weight":0.5})),
            (
                "layout.links",
                json!([{"from":{"unit":"a"},"to":{"unit":"b"},"strength":0.5,"effect":"charge"}]),
            ),
        ])?;
        let provider = Fake::new(|r| {
            if drafting(r) && current(r) == "report" {
                let value = match actor(r) {
                    "a" => 1.0,
                    "b" => 0.25,
                    _ => 0.5,
                };
                return answer("ready").with_calls(vec![level(value)]);
            }
            answer("done")
        });
        let mut h = open(&root, &memory, policy, provider, None).await?;
        let out = h.run("report").await?;
        assert_eq!(selection(&out.events), [("b", Some(0.75))]);
        assert_eq!(
            notices(&out.events),
            [Observation::Coupled {
                link: 0,
                effect: Effect::Charge,
                affected: 1
            }]
        );
        // The saved level is the one the choice used.
        assert_eq!(h.session.activation_history["b"].value, 0.75);
        h.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn outside_contact_observes_a_completed_reply_without_inspecting_input_text() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let policy = profile(&[(
            "layout.outside",
            json!([
                {"party":"person","unit":"b","on_input":0.85,"after_reply":0.25}
            ]),
        )])?;
        let provider = Fake::new(|r| {
            if drafting(r) && actor(r) == "a" && current(r) == "private text" {
                return answer("candidate").with_calls(vec![level(0.5)]);
            }
            answer("done")
        });
        let mut h = open(&root, &memory, policy, provider.clone(), None).await?;
        let contact = |exchange| Observation::Contact {
            contact: 0,
            party: Party::Person,
            exchange,
        };
        let first = h.run("private text").await?;
        assert_eq!(selection(&first.events), [("b", Some(0.85))]);
        assert_eq!(
            notices(&first.events),
            [contact(Exchange::Input), contact(Exchange::Reply)]
        );
        let saved = serde_json::to_value(&h.session)?;
        assert_eq!(saved["arrangement"]["progress"], json!({"replied":[0]}));
        assert!(!saved["arrangement"].to_string().contains("private"));
        let second = h.run("private text").await?;
        assert_eq!(selection(&second.events), [("a", Some(0.5))]);
        assert_eq!(notices(&second.events), [contact(Exchange::FollowUp)]);
        let third = h.run("different").await?;
        assert_eq!(selection(&third.events), [("b", Some(0.85))]);
        assert_eq!(notices(&third.events), notices(&first.events));
        h.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    })
    .await
}

#[test]
fn public_notices_reject_invalid_or_unbounded_information() -> Result<()> {
    let typed = Observation::Tier {
        tier: 2,
        reason: Reason::Failed,
    };
    let event = Event::Arrangement {
        actor: "pool".into(),
        notice: typed,
    };
    let round_trip: Event = serde_json::from_str(&serde_json::to_string(&event)?)?;
    assert_eq!(notices(&[round_trip]), [typed]);
    for (actor,detail) in [
        ("wrong",event.detail()),
        ("pool",json!({"rule":"blocked","link":128}).to_string()),
        ("pool",json!({"rule":"tier","tier":129,"reason":"first"}).to_string()),
        ("pool",json!({"rule":"strength","link":0,"strength":1.1}).to_string()),
        ("pool",json!({"rule":"coupled","link":1,"affected":1,"effect":{"reach":{"distance":0.0}}}).to_string()),
        ("pool",json!({"rule":"contact","contact":0,"party":"person","exchange":"input","note":"private"}).to_string()),
        ("pool",format!("{}{}",event.detail()," ".repeat(8192))),
    ]{
        let guarded=Event::from_wire_v2("arrangement".into(),actor.into(),detail);
        assert!(matches!(guarded,Event::Withheld{..}));
        assert!(!guarded.detail().contains("private"));
    }
    Ok(())
}

#[tokio::test]
async fn a_shortlist_holds_only_the_peers_it_actually_considered() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Fake::new(|_| answer("done"));
        let shape = Shape::Shortlist {
            k: 1.try_into()?,
            scope: Scope::Turn,
            returns: ReturnRule::Addressed,
            joins: Joins::None,
        };
        let policy = profile(&[
            ("layout.regions", json!({"front":["a","b"]})),
            (
                "layout.order",
                json!({"tiers":[{"region":"front"},{"unit":"c"}],"return_after":1}),
            ),
            (
                "flow.participation",
                json!(Participation {
                    shape,
                    change: None
                }),
            ),
        ])?;
        let mut h = open(&root, &memory, policy, provider.clone(), None).await?;
        assert_eq!(h.run("choose").await?.speaker, "a");
        assert_eq!(
            h.session.missed_deliberations,
            BTreeMap::from([("b".into(), 1)])
        );
        let retired = h
            .apply_dream(vec![DreamProposal::Retire { id: "a".into() }])
            .await?;
        assert_eq!(retired.accepted.len(), 1, "{:?}", retired.rejected);
        let next = h.run("first left").await?;
        assert_eq!(next.speaker, "c");
        assert_eq!(
            notices(&next.events),
            [Observation::Tier {
                tier: 1,
                reason: Reason::Unavailable
            }]
        );
        assert_eq!(h.session.missed_deliberations["b"], 2);
        assert_eq!(h.run_for("address", Some("b")).await?.speaker, "b");
        h.focus(None).await?;
        let returned = h.run("choose again").await?;
        assert_eq!(returned.speaker, "b");
        assert_eq!(
            notices(&returned.events),
            [Observation::Tier {
                tier: 0,
                reason: Reason::Return
            }]
        );
        let drafts: Vec<_> = provider
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| drafting(r))
            .map(|r| actor(r).to_owned())
            .collect();
        assert_eq!(drafts, ["a", "c", "b", "b"]);
        h.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    })
    .await
}

/// Condition ceilings apply again when a tier opens after a failed
/// request. A paced source supplies the current level to coupling.
#[tokio::test]
async fn conditions_bound_the_reserve_and_shape_the_source_before_coupling() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let limited = profile(&[
            order(),
            (
                "condition.level",
                json!({
                    "name":"capacity","minimum":0.0,"maximum":1.0,"initial":0.0,
                    "signals":{"ambient":{"source":"surroundings","at_zero":0.0,
                        "at_one":1.0,"ambient":{"value":0.0,"confidence":1.0}}},
                    "zones":[{"name":"one","from":0.0,"limit":1}]
                }),
            ),
        ])?;
        let first = Arc::new(FailFirst::default());
        let mut h = open(&root, &memory, limited, first.clone(), None).await?;
        let denied = h.run("one place").await.unwrap_err();
        assert!(
            format!("{denied:#}").contains("all peers failed"),
            "{denied:#}"
        );
        assert_eq!(first.calls(), [("a".into(), true)]);
        h.shutdown(false).await?;
        drop(h);

        let paced = profile(&[
            (
                "condition.pace",
                json!({"a":{"baseline":0.0,"rise":0.125,"recovery":0.25,"threshold":0.1}}),
            ),
            (
                "layout.links",
                json!([{"from":{"unit":"a"},"to":{"unit":"b"},
                "strength":1.0,"effect":"charge"}]),
            ),
        ])?;
        let provider = Fake::new(|r| {
            if drafting(r) && current(r) == "paced" && actor(r) != "c" {
                return answer("ready").with_calls(vec![level(if actor(r) == "a" {
                    1.0
                } else {
                    0.25
                })]);
            }
            answer("done")
        });
        let mut h = open(&root, &memory, paced, provider, None).await?;
        let out = h.run("paced").await?;
        assert_eq!(selection(&out.events), [("b", Some(0.375))]);
        assert_eq!(h.session.paced["a"].value, 0.125);
        h.shutdown(false).await?;
        memory.close().await?;
        Ok(())
    })
    .await
}

/// Focus directs an undirected turn under the reference precedence. When
/// current bids decide, it only breaks a tie, so the tiers still apply.
#[tokio::test]
async fn focus_lifts_the_ranking_only_when_it_directs_the_turn() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        for (precedence, focus, asked, speaker) in [
            ("target_then_bids", "a", &["a"][..], "a"),
            ("target_then_bids", "c", &["a"], "a"),
            ("target_then_focus", "c", &["a", "b", "c"], "c"),
        ] {
            let root = tempfile::tempdir()?;
            let provider = Fake::new(|r| {
                if !drafting(r) {
                    return answer("done");
                }
                answer("ready").with_calls(vec![level(if actor(r) == "a" { 0.5 } else { 0.9 })])
            });
            let policy = profile(&[
                order(),
                ("facing.source", json!("bid")),
                ("facing.precedence", json!(precedence)),
            ])?;
            let mut h = open(&root, &memory, policy, provider.clone(), None).await?;
            h.config.max_rounds = 1;
            h.focus(Some(focus)).await?;
            let result = h.run("undirected").await?;
            assert_eq!(result.speaker, speaker, "{precedence} {focus}");
            let mut drafts: Vec<_> = provider
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|r| drafting(r))
                .map(|r| actor(r).to_owned())
                .collect();
            drafts.sort();
            assert_eq!(drafts, asked, "{precedence} {focus}");
            h.shutdown(false).await?;
        }
        memory.close().await
    })
    .await
}

/// A matched cue enters a relationship at its declared level. When current
/// bids decide a ranked turn, it needs its members in the open tier, as they
/// alone were asked. Otherwise it would answer without their drafts.
#[tokio::test]
async fn an_engaged_relationship_competes_from_the_tier_its_members_hold() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(engaged())).await
}

async fn engaged() -> Result<()> {
    let memory = MemoryStore::temporary().await?;
    let ranked = json!([{"unit":"a"},{"unit":"b"},{"unit":"c"}]);
    let paired = json!([{"region":"pair"},{"unit":"a"}]);
    // The last column is the individual who answers instead of the group.
    for (precedence, tiers, members, asked, individual) in [
        (
            "target_then_bids",
            &ranked,
            ["b", "c"],
            &["a"][..],
            Some("a"),
        ),
        ("target_then_bids", &ranked, ["a", "b"], &["a"], Some("a")),
        ("target_then_bids", &paired, ["b", "c"], &["b", "c"], None),
        (
            "target_then_focus",
            &ranked,
            ["b", "c"],
            &["a", "b", "c"],
            None,
        ),
    ] {
        let case = format!("{precedence} {tiers} {members:?}");
        let root = tempfile::tempdir()?;
        let provider = Fake::new(|r| {
            if drafting(r) && current(r) == "check both" {
                return answer("ready").with_calls(vec![level(0.5)]);
            }
            answer("done")
        });
        let policy = profile(&[
            ("facing.source", json!("bid")),
            ("facing.precedence", json!(precedence)),
            ("layout.regions", json!({"pair":["b","c"]})),
            ("layout.order", json!({"tiers":tiers,"return_after":1})),
            (
                "peering.relationships",
                json!({"alliance":{"activate":[{"cue":"check both"}],"activation":0.7}}),
            ),
        ])?;
        let mut h = open(&root, &memory, policy, provider.clone(), None).await?;
        let group = h
            .relate(RelationshipKind::Alliance, members.map(Into::into).to_vec())
            .await?
            .id;
        h.focus(None).await?;
        let result = h.run("check both").await?;
        let requests = std::mem::take(&mut *provider.requests.lock().unwrap());
        let drafts: BTreeSet<_> = requests.iter().filter(|r| drafting(r)).map(actor).collect();
        assert!(drafts.iter().eq(asked), "{case}: {drafts:?}");
        let (speaker, score, contributors) = match individual {
            Some(id) => (id, 0.5, vec![id]),
            None => (group.as_str(), 0.7, members.to_vec()),
        };
        assert_eq!(
            selection(&result.events),
            [(speaker, Some(score))],
            "{case}"
        );
        let delivered: Vec<_> = result
            .events
            .iter()
            .filter_map(|e| match e {
                Event::PeerWork { actor, route }
                    if route.movement == crate::WorkMovement::Contribution =>
                {
                    Some(actor.as_str())
                }
                _ => None,
            })
            .collect();
        assert_eq!(delivered, contributors, "{case}");
        h.shutdown(false).await?;
    }
    memory.close().await
}
