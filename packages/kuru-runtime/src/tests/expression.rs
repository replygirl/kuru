use super::{
    fixture_mode::{actor, current},
    *,
};
use crate::{Event, ExpressionNotice};
use kuru_core::{
    ModeProfile,
    declaration::{ModeDeclaration, Statement},
    expression::{View, Voice, Wearing},
};
use serde_json::Value;

fn declared(influence: Value, voice: Value) -> (ModeDeclaration, Vec<String>) {
    let mut mode = ModeDeclaration::empty(Mode::Freudian);
    let mut parts = ModeProfile::builtin(Mode::Freudian).roles.seeds();
    let ids = parts.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    parts[2].instruction.clear();
    for (key, value) in [
        ("roles.seeds", json!(parts)),
        (
            "units.kinds",
            json!({(ids[2].clone()):{
                "kind":"drive","effect":{"raise":ids[0]},"degree":0.85
            }}),
        ),
        ("expression.influences", json!({(ids[2].clone()):influence})),
        ("expression.voices", json!({(ids[0].clone()):voice})),
        (
            "expression.faces",
            json!({(ids[0].clone()):{
                "name":"calm","concealment":0.75,"outward":0.125,"initial":"worn"
            }}),
        ),
        ("expression.observer", json!("process")),
    ] {
        mode.statements.insert(key.into(), Statement::Value(value));
    }
    (mode, ids)
}
async fn open(
    root: &TempDir,
    memory: &MemoryStore,
    provider: &Arc<Fake>,
    mode: ModeProfile,
    session: Option<&str>,
) -> Result<Harness> {
    open_with(root, memory, provider.clone(), mode, session).await
}

async fn open_with(
    root: &TempDir,
    memory: &MemoryStore,
    provider: Arc<dyn Provider>,
    mode: ModeProfile,
    session: Option<&str>,
) -> Result<Harness> {
    let settings = Config {
        provider: "demo".into(),
        model: "demo".into(),
        mode: Mode::Freudian,
        max_rounds: 1,
        dream_every: 0,
        dream_on_exit: false,
        ..Config::default()
    };
    Harness::new_with_test_profile(
        settings,
        root.path(),
        memory.clone(),
        provider,
        session,
        mode,
    )
    .await
}

fn take(provider: &Fake) -> Vec<CompletionRequest> {
    std::mem::take(&mut provider.requests.lock().unwrap())
}

fn profile(voice: Voice, view: View) -> Result<ModeProfile> {
    let (mut mode, _) = declared(
        json!({"kind":"image","description":"A closed gate"}),
        json!(voice),
    );
    mode.statements
        .insert("expression.observer".into(), Statement::Value(json!(view)));
    let mut profile = mode.resolve(16)?;
    profile.activation.source = kuru_core::ActivationSource::ReportOrDraft(0.125);
    Ok(profile)
}

fn provider() -> Arc<Fake> {
    Fake::new(|request| {
        if request.actor == "observer" {
            return answer("visible only to the person");
        }
        if request.instructions.contains("Phase: public exchange") {
            return answer("second public marker");
        }
        if request.instructions.contains("Phase: speak") {
            return answer("first public marker");
        }
        answer("individual draft").with_calls(vec![call(
            "state_report",
            json!({"activation":0.25,"note":"private state marker"}),
        )])
    })
}

#[tokio::test]
async fn silent_image_and_face_are_separate_from_the_speaker_and_the_record_survives_replay()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let mode = profile(Voice::Whole {}, View::Process)?;
        let ids = mode.roles.authored_order();
        let provider = provider();
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let mut h = open(&root, &memory, &provider, mode.clone(), None).await?;
        let token = CancellationToken::new();
        assert!(h.reply_drivers(None).await.is_err());
        assert!(h.set_face("absent", Wearing::Worn).await.is_err());
        assert!(h.faces()[0].contains("worn"));
        h.set_face(&ids[0], Wearing::Identified).await?;
        let run = h
            .run_local_controlled("user marker", None, "one-face", &token)
            .await?;
        let output = &run.output;
        assert_eq!(output.speaker, ids[0]);
        assert_eq!(
            output.text,
            format!(
                "[{} · as the whole · face calm]\nfirst public marker",
                mode.roles.seeds()[0].name
            )
        );
        assert!(
            output.events.iter().any(
                |e| matches!(e,Event::SpeakerSelection{activation:Some(level),..} if *level>=0.85)
            ),
            "{:?}",
            output.events
        );
        let requests = take(&provider);
        assert!(!requests.is_empty());
        for request in &requests {
            assert!(!request.actor.ends_with(&ids[2]));
            let encoded = serde_json::to_string(request)?;
            assert!(!encoded.contains("A closed gate"));
            assert!(!encoded.contains(&format!("\\\"sender\\\":\\\"{}\\\"", ids[2])));
        }
        let record = h.reply_drivers(None).await?;
        assert_eq!(output.drivers(), record);
        let lines = record.join("\n");
        for fact in [
            &ids[2],
            "image 0.850",
            "A closed gate",
            "taken as the whole",
            "concealment 0.750",
            "reported 0.250",
            "differs",
        ] {
            assert!(lines.contains(fact), "missing {fact}: {lines}");
        }
        assert!(!lines.contains("private state marker") && !lines.contains("individual draft"));
        let count = h.session_usage().await?.invocation_count;
        assert_eq!(h.observe_reply(&token).await?, "visible only to the person");
        let calls = take(&provider);
        assert_eq!(calls.len(), 1);
        let observed = &calls[0];
        assert!(observed.tools.is_empty() && observed.messages.len() == 1);
        assert_eq!(observed.current_message_count, None);
        let full = serde_json::to_string(observed)?;
        assert!(full.contains("peer_deliveries") && full.contains("speaker_choices"));
        for phrase in [
            "user marker",
            "public marker",
            "individual draft",
            "private state marker",
            "A closed gate",
            "calm",
        ] {
            assert!(!full.contains(phrase), "{phrase}");
        }
        assert_eq!(count + 1, h.session_usage().await?.invocation_count);
        h.set_face(&ids[0], Wearing::Worn).await?;
        h.set_face(&ids[0], Wearing::Off).await?;
        h.set_face(&ids[0], Wearing::Off).await?;
        let id = h.session.id.clone();
        h.shutdown(false).await?;
        drop(h);
        let mut h = open(&root, &memory, &provider, mode, Some(&id)).await?;
        assert!(h.faces()[0].contains("off"));
        let replay = h
            .run_local_controlled("user marker", None, "one-face", &token)
            .await?;
        assert!(replay.reused && take(&provider).is_empty());
        assert_eq!(replay.output.drivers(), record);
        let next = h.run("another question").await?;
        assert!(!next.text.contains("face calm"));
        assert_eq!(h.reply_drivers(Some(1)).await?, record);
        assert_ne!(h.reply_drivers(None).await?, record);
        assert!(!serde_json::to_string(&take(&provider))?.contains("visible only to the person"));
        h.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn exchanges_reveal_only_final_words_and_observation_cannot_dispatch() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let ids = ModeProfile::builtin(Mode::Freudian).roles.authored_order();
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = provider();
        let mode = profile(
            Voice::Exchange {
                with: ids[1].clone(),
            },
            View::Public,
        )?;
        let mut h = open(&root, &memory, &provider, mode.clone(), None).await?;
        let out = h.run("user marker").await?;
        let requests = take(&provider);
        let parts = mode.roles.seeds();
        let speaker = requests
            .iter()
            .find(|r| r.instructions.contains("Phase: speak"))
            .unwrap();
        assert!(!current(speaker).contains("ask_consent"));
        assert!(
            out.text
                .contains(&format!("{} ↔ {}", parts[0].name, parts[1].name))
        );
        assert!(
            out.text.ends_with(&format!(
                "{}\nfirst public marker\n\n{}\nsecond public marker",
                parts[0].name, parts[1].name
            )),
            "{}",
            out.text
        );
        let last = requests.last().unwrap();
        assert!(last.actor.ends_with(&ids[1]) && last.tools.is_empty());
        assert!(
            last.messages
                .iter()
                .any(|m| m.text_projection().contains("first public marker"))
        );
        let token = CancellationToken::new();
        h.observe_reply(&token).await?;
        let seen = take(&provider);
        assert_eq!(seen.len(), 1);
        let input: Value = serde_json::from_str(&seen[0].messages[0].text_projection())?;
        assert_eq!(input, json!({"public_reply":out.text}));
        assert!(seen[0].tools.is_empty());
        let id = h.session.id.clone();
        h.shutdown(false).await?;
        drop(h);
        let rogue = Fake::new(|_| {
            answer("invalid").with_calls(vec![call(
                "file_write",
                json!({"path":"forbidden","content":"no"}),
            )])
        });
        let mut h = open(&root, &memory, &rogue, mode, Some(&id)).await?;
        assert!(h.observe_reply(&token).await.is_err());
        assert_eq!(take(&rogue).len(), 1);
        assert!(!root.path().join("forbidden").exists());
        token.cancel();
        assert!(h.observe_reply(&token).await.is_err());
        assert!(take(&rogue).is_empty());
        h.shutdown(false).await
    })
    .await
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Second {
    Answers,
    Fails,
    CallsATool,
    SaysNothing,
    Cancels,
}

/// The ordinary script, except for the second speaker of an exchange.
struct Exchange {
    script: Arc<Fake>,
    second: Mutex<Second>,
    long: AtomicBool,
    token: CancellationToken,
}

#[async_trait]
impl Provider for Exchange {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }
    async fn stream(
        &self,
        request: CompletionRequest,
        sink: &mut dyn kuru_connectors::ProviderSink,
    ) -> Result<()> {
        let second = *self.second.lock().unwrap();
        let exchange = request.instructions.contains("Phase: public exchange");
        let first = request.instructions.contains("Phase: speak");
        let mut reply = self.script.complete(request).await?;
        if exchange {
            reply = match second {
                Second::Answers => reply,
                Second::Fails => anyhow::bail!("the second speaker is unavailable"),
                Second::CallsATool => answer("").with_calls(vec![call(
                    "file_write",
                    json!({"path":"forbidden","content":"no"}),
                )]),
                Second::SaysNothing => answer(" "),
                Second::Cancels => {
                    self.token.cancel();
                    reply
                }
            };
        } else if first && self.long.load(Ordering::SeqCst) {
            reply = answer(&"x".repeat(crate::bus::MAX_PEER_BYTES + 1));
        }
        sink.emit(kuru_connectors::ProviderEvent::Completed(reply))
            .await
    }
}

#[tokio::test]
async fn a_finished_first_answer_survives_a_second_speaker_who_cannot_reply() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let ids = ModeProfile::builtin(Mode::Freudian).roles.authored_order();
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = Arc::new(Exchange {
            script: provider(),
            second: Mutex::new(Second::Answers),
            long: AtomicBool::new(false),
            token: CancellationToken::new(),
        });
        let mode = profile(
            Voice::Exchange {
                with: ids[1].clone(),
            },
            View::Public,
        )?;
        let names = mode.roles.seeds();
        let (first, second) = (&names[0].name, &names[1].name);
        let both = format!("{first}\nfirst public marker\n\n{second}\nsecond public marker");
        let mut h = open_with(&root, &memory, provider.clone(), mode, None).await?;
        for fault in [Second::Fails, Second::CallsATool, Second::SaysNothing] {
            *provider.second.lock().unwrap() = fault;
            let out = h.run("user marker").await?;
            assert_eq!(out.speaker, ids[0], "{fault:?}");
            assert_eq!(
                out.text,
                format!("[{first} · no reply from {second} · face calm]\nfirst public marker"),
                "{fault:?}"
            );
            assert!(
                out.events
                    .iter()
                    .any(|e| matches!(e, Event::Error { actor, .. } if *actor == ids[1])),
                "{fault:?}"
            );
            assert!(
                h.reply_drivers(None)
                    .await?
                    .join("\n")
                    .contains(&format!("no reply from {second}"))
            );
            assert!(!root.path().join("forbidden").exists());
            // Nothing of the failed request is left to block the next one.
            *provider.second.lock().unwrap() = Second::Answers;
            assert!(h.run("once more").await?.text.ends_with(&both), "{fault:?}");
        }

        provider.long.store(true, Ordering::SeqCst);
        take(&provider.script);
        let long = h.run("a long answer").await?;
        assert!(long.text.len() > crate::bus::MAX_PEER_BYTES);
        assert!(long.text.contains(&format!("no reply from {second}")));
        assert!(
            !take(&provider.script)
                .iter()
                .any(|r| r.instructions.contains("Phase: public exchange"))
        );
        provider.long.store(false, Ordering::SeqCst);

        *provider.second.lock().unwrap() = Second::Cancels;
        let stopped = h
            .run_cancellable("stop here", None, &provider.token)
            .await
            .unwrap_err();
        assert!(crate::turn_was_cancelled(&stopped), "{stopped:#}");
        h.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn an_exchange_without_a_second_place_stops_before_either_speaks() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let ids = ModeProfile::builtin(Mode::Freudian).roles.authored_order();
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = provider();
        let (mut decl, _) = declared(
            json!({"kind":"pressure"}),
            json!({"as":"exchange","with":ids[1]}),
        );
        decl.statements.insert(
            "flow.participation".into(),
            Statement::Value(json!({"shape":{"shortlist":{
                "k":1,"scope":"turn","returns":"addressed","joins":"mail"
            }}})),
        );
        let mut h = open(&root, &memory, &provider, decl.resolve(16)?, None).await?;
        let error = h.run("one place").await.unwrap_err();
        assert!(
            format!("{error:#}").contains("shortlist is full"),
            "{error:#}"
        );
        let requests = take(&provider);
        assert!(!requests.is_empty());
        assert!(!requests.iter().any(|r| {
            r.instructions.contains("Phase: speak")
                || r.instructions.contains("Phase: public exchange")
        }));
        h.shutdown(false).await
    })
    .await
}

#[tokio::test]
async fn a_public_exchange_needs_the_second_speakers_contact_grant() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use crate::{Consent, InteractionNotice};
        use kuru_core::interaction::Step;

        let mut decl = ModeDeclaration::empty(Mode::Freudian);
        let ids = decl.resolve(16)?.roles.authored_order();
        for (key, value) in [
            ("work.order", json!("direct")),
            ("peering.consent", json!({"contact":"hold"})),
            (
                "expression.voices",
                json!({(ids[0].clone()):{"as":"exchange","with":ids[1]}}),
            ),
        ] {
            decl.statements.insert(key.into(), Statement::Value(value));
        }
        let mode = decl.resolve(16)?;
        for (holder, decision, expected) in [
            (None, "", Consent::Missing),
            (Some(&ids[1]), "decline", Consent::Declined),
            (Some(&ids[2]), "accept", Consent::Missing),
            (Some(&ids[1]), "accept", Consent::Accepted),
        ] {
            let root = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let to = holder.cloned();
            let asked = AtomicBool::new(false);
            let provider = Fake::new(move |r| {
                if r.instructions.contains("Phase: public exchange") {
                    return answer("second public marker");
                }
                if r.instructions.contains("Phase: peer consultation:") {
                    return answer(decision);
                }
                if let Some(peer) = &to
                    && !asked.swap(true, Ordering::SeqCst)
                {
                    return answer("private proposal").with_calls(vec![call(
                        "ask_consent",
                        json!({"to":peer,"step":"contact"}),
                    )]);
                }
                answer("first public marker")
            });
            let mut h = open(&root, &memory, &provider, mode.clone(), None).await?;
            let out = h.run_for("check", Some(&ids[0])).await?;
            let requests = take(&provider);
            let granted = expected == Consent::Accepted;
            // The invitation costs one consultation and one return to the first speaker.
            let calls = 1 + 2 * usize::from(holder.is_some()) + usize::from(granted);
            assert_eq!(requests.len(), calls, "{holder:?} {decision}: {}", out.text);
            assert_eq!(h.session_usage().await?.invocation_count, calls as u64);
            assert_eq!(out.input_tokens, 7 * calls as u64);
            assert!(out.events.iter().any(|e| matches!(e,
                Event::Interaction { actor, notice: InteractionNotice::Consent {
                    holder, step: Step::Contact, decision, ..
                }} if actor == &ids[0] && holder == &ids[1] && *decision == expected
            )));
            let speaking = &requests[0];
            assert_eq!(actor(speaking), ids[0]);
            assert!(speaking.instructions.contains("Phase: speak"));
            assert!(current(speaking).contains("ask_consent"));
            if let Some(peer) = holder {
                let invitation = &requests[1];
                assert_eq!(actor(invitation), peer);
                assert!(invitation.tools.is_empty());
                assert!(
                    invitation
                        .instructions
                        .contains("Phase: peer consultation:")
                );
                let sent = serde_json::to_string(invitation)?;
                assert!(
                    sent.contains("contact")
                        && !sent.contains("private proposal")
                        && !sent.contains("first public marker")
                );
            }
            let exchanges: Vec<_> = requests
                .iter()
                .filter(|r| r.instructions.contains("Phase: public exchange"))
                .collect();
            assert_eq!(exchanges.len(), usize::from(granted));
            assert!(out.text.contains("first public marker"));
            if granted {
                assert!(out.text.contains("second public marker"));
                assert_eq!(actor(exchanges[0]), ids[1]);
                let sent = serde_json::to_string(exchanges[0])?;
                assert!(sent.contains("first public marker") && !sent.contains("private proposal"));
                let later = h.run_for("next", Some(&ids[0])).await?;
                assert!(later.text.contains("no reply from"));
                assert_eq!(take(&provider).len(), 1);
            } else {
                assert!(
                    out.text.contains("no reply from")
                        && !out.text.contains("second public marker")
                );
            }
            h.shutdown(false).await?;
            memory.close().await?;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn hidden_peers_and_withheld_attribution_never_reach_a_public_exchange() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let ids = ModeProfile::builtin(Mode::Freudian).roles.authored_order();
        for source in [
            json!({"kind":"peer","id":ids[1]}),
            json!({"kind":"attribution","sender":ids[1],"flow":"contribution"}),
            json!({"kind":"receive","sender":ids[1],"flow":"contribution"}),
        ] {
            let root = tempfile::tempdir()?;
            let memory = MemoryStore::temporary().await?;
            let provider = provider();
            let (mut decl, _) = declared(
                json!({"kind":"pressure"}),
                json!({"as":"exchange","with":ids[1]}),
            );
            decl.statements.insert(
                "visibility.withhold".into(),
                Statement::Value(json!([
                    {"id":"private","actor":ids[0],"source":source}
                ])),
            );
            let mut h = open(&root, &memory, &provider, decl.resolve(16)?, None).await?;
            let err = h
                .run_for("try an exchange", Some(&ids[0]))
                .await
                .unwrap_err();
            assert!(format!("{err:#}").contains("withheld"), "{err:#}");
            assert!(
                !take(&provider)
                    .iter()
                    .any(|r| r.instructions.contains("Phase: speak")
                        || r.instructions.contains("public exchange"))
            );
            assert!(h.reply_drivers(None).await.is_err());
            h.shutdown(false).await?;
            drop(h);
            close_stores([memory]).await;
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn default_modes_make_no_observation_and_do_not_index_turns() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = tempfile::tempdir()?;
        let memory = MemoryStore::temporary().await?;
        let provider = provider();
        let mut h = open(
            &root,
            &memory,
            &provider,
            ModeProfile::builtin(Mode::Freudian),
            None,
        )
        .await?;
        let output = h.run("ordinary").await?;
        assert_eq!(output.text, "first public marker");
        assert!(output.speaking_label().is_none() && h.faces().is_empty());
        assert!(
            !output
                .events
                .iter()
                .any(|e| matches!(e, Event::Expression { .. }))
        );
        take(&provider);
        assert!(h.reply_drivers(None).await.is_err());
        assert!(h.observe_reply(&CancellationToken::new()).await.is_err());
        assert!(take(&provider).is_empty());
        h.shutdown(false).await
    })
    .await
}

#[test]
fn projection_withholds_unknown_speakers_or_invalid_levels() {
    let malformed = Event::Expression {
        actor: "safe".into(),
        notice: Box::new(ExpressionNotice::Voice {
            names: BTreeMap::new(),
            voice: Some(Voice::OnBehalf {
                of: "peer\nbad".into(),
            }),
            showing: None,
            reported: Some(0.1),
            unanswered: false,
        }),
    };
    assert!(matches!(malformed.projected(), Event::Withheld { .. }));
}
