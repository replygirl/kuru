//! Capture what the selected actor actually receives, including the second
//! completion after a tool. No provider account or network is involved.
use super::*;
use crate::{DestinationDecision, PersonalApprovals, PersonalCommand, PersonalState};
use anyhow::Context;
use kuru_connectors::{ContextDestination, ResponsesProvider};
use kuru_core::{DeclaredMemory, PersonalMemory, visibility::SharedStore};
use kuru_memory::{
    OpenOptions, PersonalIdentity,
    project::{ParentDirectories, PersonalChoice, PersonalSelection},
    test_support,
};
use kuru_platform::fs::Directory;
use std::{
    path::Path,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

mod search;
mod shared_profile;
mod unscoped;

enum Action {
    Write,
    Profile(Vec<ToolCall>),
    RerouteProfile(ToolCall),
    Revoke,
    Replace,
    Disable(Box<(ParentDirectories, PersonalChoice)>),
}

struct Recorder {
    target: ContextDestination,
    changed: ContextDestination,
    approved: AtomicBool,
    approval_checks: AtomicUsize,
    replace: AtomicBool,
    approve_both: AtomicBool,
    reroute_digest: AtomicBool,
    hold_digest: AtomicBool,
    digest_entered: tokio::sync::Notify,
    digest_released: tokio::sync::Notify,
    action: Mutex<Option<Action>>,
    /// Runs when the next dream asks its first part.
    dream: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    captured: Mutex<Vec<CompletionRequest>>,
}

impl Recorder {
    fn new() -> Result<Self> {
        let recipient = |base| {
            ResponsesProvider::new(base, "")?
                .destination()
                .context("fixture endpoint")
        };
        Ok(Self {
            target: recipient("https://first.test/")?,
            changed: recipient("https://changed.test/")?,
            approved: AtomicBool::new(true),
            approval_checks: AtomicUsize::new(0),
            replace: AtomicBool::new(false),
            approve_both: AtomicBool::new(false),
            reroute_digest: AtomicBool::new(false),
            hold_digest: AtomicBool::new(false),
            digest_entered: Default::default(),
            digest_released: Default::default(),
            action: Mutex::default(),
            dream: Mutex::default(),
            captured: Mutex::default(),
        })
    }

    fn take(&self) -> Vec<CompletionRequest> {
        std::mem::take(&mut *self.captured.lock().unwrap())
    }
}

impl PersonalApprovals for Recorder {
    fn permission<'a>(
        &'a self,
        project: &'a str,
        store: &'a PersonalSelection,
        target: &'a ContextDestination,
        decision: DestinationDecision,
    ) -> futures::future::BoxFuture<'a, Result<bool>> {
        Box::pin(async move {
            assert!(project.starts_with("project/"));
            assert!(store.scope().starts_with("personal/"));
            assert!(!store.instance().is_empty());
            assert!(matches!(decision, DestinationDecision::Check));
            self.approval_checks.fetch_add(1, Ordering::Relaxed);
            Ok(self.approved.load(Ordering::Acquire)
                && (*target == self.target
                    || self.approve_both.load(Ordering::Acquire) && *target == self.changed))
        })
    }
}

#[async_trait]
impl Provider for Recorder {
    fn destination(&self) -> Option<ContextDestination> {
        Some(
            if self.replace.load(Ordering::Acquire) {
                &self.changed
            } else {
                &self.target
            }
            .clone(),
        )
    }

    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(Vec::new())
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let dreaming = request
            .tools
            .iter()
            .any(|tool| tool.name == "dream_suggest");
        if dreaming && let Some(observe) = self.dream.lock().unwrap().take() {
            observe();
        }
        let personal = dreaming && request.instructions.contains("PERSONAL-OWNER");
        // Undo archives the first addition. The second change must use a
        // different name to remain independently reversible.
        let proposed = if request.instructions.contains("PERSONAL-DREAM") {
            "Mapper"
        } else {
            "Observer"
        };
        let digest = request.instructions.contains("Phase: dream digest");
        if digest && self.reroute_digest.swap(false, Ordering::AcqRel) {
            self.replace.store(true, Ordering::Release);
        }
        if digest && self.hold_digest.swap(false, Ordering::AcqRel) {
            self.digest_entered.notify_one();
            self.digest_released.notified().await;
        }
        let action = if speaking(&request) {
            self.action.lock().unwrap().take()
        } else {
            None
        };
        self.captured.lock().unwrap().push(request);
        let remember = |id: &str, arguments| ToolCall {
            id: id.into(),
            name: "remember".into(),
            arguments,
        };
        let calls = match action {
            Some(Action::Profile(calls)) => calls,
            Some(Action::RerouteProfile(call)) => {
                self.replace.store(true, Ordering::Release);
                vec![call]
            }
            Some(Action::Write) => vec![
                remember("forgot-scope", json!({"text":"UNSCOPED"})),
                remember("wrong-scope", json!({"scope":"project","text":"MISPLACED"})),
                remember("mine", json!({"scope":"personal","text":"PERSONAL-OWNER"})),
                remember(
                    "store",
                    json!({"store":"habits","scope":"personal","text":"PERSONAL-HABITS"}),
                ),
            ],
            Some(action) => {
                match action {
                    Action::Revoke => self.approved.store(false, Ordering::Release),
                    Action::Replace => self.replace.store(true, Ordering::Release),
                    Action::Disable(approval) => {
                        let (tree, on) = *approval;
                        tree.set_personal(Some(on), PersonalChoice::Off).await?;
                    }
                    Action::Write | Action::Profile(_) | Action::RerouteProfile(_) => {
                        unreachable!()
                    }
                }
                vec![remember(
                    "revoked",
                    json!({"scope":"personal","text":"UNAPPROVED"}),
                )]
            }
            None if personal => vec![ToolCall {
                id: "observer".into(),
                name: "dream_suggest".into(),
                arguments: json!({
                    "action": "add",
                    "name": proposed,
                    "role": profile().roles.seeds()[0].role,
                    "instruction": "Observe choices"
                }),
            }],
            None => Vec::new(),
        };
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            if digest {
                "PERSONAL-DIGEST"
            } else if personal {
                "PERSONAL-DREAM"
            } else if matches!(&calls[..], [call] if call.id=="local-note") {
                "LOCAL-COMPANION"
            } else if !dreaming && !calls.is_empty() {
                "PERSONAL-COMPANION"
            } else if dreaming {
                "PROJECT-DREAM"
            } else {
                "ordinary response"
            },
            calls,
            1,
            1,
        )))
        .await
    }
}

fn speaking(request: &CompletionRequest) -> bool {
    request.instructions.contains("Phase: speak and act")
}

fn profile() -> ModeProfile {
    digest_profile(false)
}

fn digest_profile(substitute: bool) -> ModeProfile {
    let mut profile = ModeProfile::builtin(Mode::Ifs);
    let parts = profile.roles.seeds();
    profile.memory = Arc::new(DeclaredMemory {
        digests: Some(kuru_core::DigestPolicy {
            trigger: kuru_core::DigestTrigger::Count { above: 1 },
            substitute,
        }),
        stores: vec![SharedStore {
            name: "habits".into(),
            readers: [parts[1].id.clone()].into(),
            writers: [parts[0].id.clone()].into(),
        }],
        personal: Some(PersonalMemory {
            parts: [parts[0].id.clone()].into(),
            stores: ["habits".into()].into(),
            ..Default::default()
        }),
        ..Default::default()
    });
    profile
}

async fn open(
    data: &Arc<Directory>,
    project: &Path,
    options: OpenOptions,
    provider: Arc<Recorder>,
) -> Result<(Box<Harness>, MemoryStore, ParentDirectories)> {
    open_with(data, project, options, provider, config(), profile(), false).await
}

async fn open_with(
    data: &Arc<Directory>,
    project: &Path,
    options: OpenOptions,
    provider: Arc<Recorder>,
    config: Config,
    profile: ModeProfile,
    interactive: bool,
) -> Result<(Box<Harness>, MemoryStore, ParentDirectories)> {
    let executable = options.supervisor.clone().context("fixture supervisor")?;
    let memory = MemoryStore::open_managed_observed(options, project.canonicalize()?, executable)
        .1
        .await?;
    let mut active = Harness::new_with_test_profile(
        config,
        project,
        memory.clone(),
        provider.clone(),
        None,
        profile,
    )
    .await?;
    let tree = ParentDirectories::for_test(active.workspace_project().clone(), data.clone());
    active.bind_personal_memory(tree.clone(), provider, interactive)?;
    Ok((Box::new(active), memory, tree))
}

async fn asks(
    harness: &mut Harness,
    recorder: &Recorder,
    actor: &str,
    prompt: &str,
) -> Result<Vec<CompletionRequest>> {
    harness.run_for(prompt, Some(actor)).await?;
    let requests = recorder.take();
    assert!(
        requests.iter().any(speaking),
        "missing speaking request for {prompt}"
    );
    Ok(requests)
}

fn withheld(requests: &[CompletionRequest]) {
    for request in requests {
        assert!(!request.instructions.contains("PERSONAL-"));
        let messages = serde_json::to_string(&request.messages).unwrap();
        for marker in ["PERSONAL-", "UNSCOPED", "MISPLACED", "UNAPPROVED"] {
            assert!(
                !messages.contains(marker),
                "personal tool arguments leaked through project history"
            );
        }
        assert!(
            request
                .tools
                .iter()
                .all(|tool| tool.parameters["properties"].get("scope").is_none())
        );
    }
}

struct Assigned(Arc<Recorder>);

impl crate::ProviderRoutes for Assigned {
    fn open<'a>(
        &'a self,
        _: &'a Config,
        name: &'a str,
        _: &'a str,
    ) -> futures::future::BoxFuture<'a, Result<Arc<dyn Provider>>> {
        Box::pin(async move {
            assert_eq!(name, "responses");
            Ok(self.0.clone() as Arc<dyn Provider>)
        })
    }
}

#[tokio::test]
async fn two_projects_require_independent_personal_choices_and_a_live_recipient() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let state = test_support::tempdir()?.with_depth_budget(12);
        let root = tempfile::tempdir()?;
        let data = Arc::new(Directory::ensure_private(state.path())?);
        let a = root.path().join("first");
        let b = root.path().join("second");
        std::fs::create_dir(&a)?;
        std::fs::create_dir(&b)?;
        let identity = PersonalIdentity::initialize(data.clone()).await?;
        let options = |scope| test_support::warmed_open_options(data.path().to_owned(), scope);
        let person = options(identity.scope().into()).await?;
        let first = options(crate::project_scope(&a)?).await?;
        let second = options(crate::project_scope(&b)?).await?;
        let body = tokio::time::timeout(
            test_support::fixture_deadline(3, 12),
            Box::pin(async {
                let parts = profile().roles.seeds();
                let owner = &parts[0].id;
                let reader = &parts[1].id;
                let peer = &parts[2].id;
                let provider = Arc::new(Recorder::new()?);
                let (mut active, memory, tree) =
                    open(&data, &a, first.clone(), provider.clone()).await?;
                let selected = tree.prepare_personal(None).await?;
                let on = PersonalChoice::On(selected.clone());
                tree.set_personal(None, on.clone()).await?;
                *provider.action.lock().unwrap() = Some(Action::Write);
                let sent = asks(&mut active, &provider, owner, "write in project A").await?;
                let speak = sent.iter().filter(|r| speaking(r)).collect::<Vec<_>>();
                assert!(speak.len() >= 2);
                let tools = &speak[0].tools;
                let remember = tools.iter().find(|tool| tool.name == "remember").unwrap();
                assert_eq!(
                    remember.parameters["properties"]["scope"]["enum"],
                    json!(["project", "personal"])
                );
                assert_eq!(
                    remember.parameters["properties"]["store"]["enum"],
                    json!(["habits"])
                );
                let followup = serde_json::to_string(&speak[1])?;
                assert!(followup.contains("requires explicit personal scope"));
                assert!(followup.contains("stored in the selected personal memory location"));
                let access = active
                    .actor_memory(&memory, owner, ActorPhase::Speak)
                    .await?;
                assert_eq!(
                    memory
                        .history_window(access.grant().notes_namespace(), 16)
                        .await?
                        .total_rows,
                    0
                );
                // Project approval for a second recipient cannot carry the
                // original recipient's personal notes or its old tool inputs.
                let other = Arc::new(Recorder::new()?);
                other.replace.store(true, Ordering::Release);
                active.config.part_models = [(
                    Mode::Ifs,
                    [(
                        owner.clone(),
                        kuru_core::ProviderSelection {
                            provider: "responses".into(),
                            choice: kuru_core::ModelPreference {
                                model: "other".into(),
                                effort: None,
                            },
                        },
                    )]
                    .into(),
                )]
                .into();
                active.use_provider_routes(Arc::new(Assigned(other.clone())));
                let reassigned = asks(&mut active, &other, owner, "assigned elsewhere").await?;
                withheld(&reassigned);
                active.config.part_models.clear();
                provider.take();

                // Withdrawing access in the writing session must also hide
                // prior tool arguments in the assistant's own conversation.
                tree.set_personal(Some(on.clone()), PersonalChoice::Off)
                    .await?;
                *provider.action.lock().unwrap() = Some(Action::Profile(vec![ToolCall {
                    id: "unoffered-search".into(),
                    name: crate::tool_results::SEARCH.into(),
                    arguments: json!({"query":"UNAPPROVED"}),
                }]));
                let off = asks(&mut active, &provider, owner, "switch off after writing").await?;
                withheld(&off);
                let mut visible = off.iter().filter(|request| speaking(request));
                let first = visible.next().context("missing offer")?;
                assert!(first.tools.iter().all(|tool| !matches!(
                    tool.name.as_str(),
                    "remember" | crate::tool_results::SEARCH
                )));
                let next = visible.next().context("missing refusal")?;
                assert!(serde_json::to_string(&next.messages)?.contains("tool is not offered"));
                tree.set_personal(Some(PersonalChoice::Off), on.clone())
                    .await?;
                // Keep the prepared managed owner alive while borrowing its
                // read-only inspection from this runtime test executable.
                let observer = tree.open_personal(&selected).await?;
                let inspection = kuru_memory::PersonalStore::open_existing(
                    &identity,
                    true,
                    person.supervisor.clone().context("fixture supervisor")?,
                )
                .await
                .context("attach read-only personal inspection")?;
                Box::pin(reviewed_dreams(
                    &mut active,
                    observer,
                    &access,
                    &provider,
                    &inspection,
                ))
                .await?;
                inspection.close().await?;
                let project = memory
                    .history_window(access.grant().namespace(), 128)
                    .await?;
                for private in ["PERSONAL-DREAM", "PERSONAL-DIGEST"] {
                    assert!(
                        !serde_json::to_string(&project.messages)?.contains(private),
                        "private consolidation leaked into project conversation history"
                    );
                }
                tree.set_personal(Some(on.clone()), PersonalChoice::Off)
                    .await?;
                withheld(&asks(&mut active, &provider, owner, "switch off after dreaming").await?);
                tree.set_personal(Some(PersonalChoice::Off), on.clone())
                    .await?;
                assert_eq!(
                    memory
                        .history_window(access.grant().notes_namespace(), 16)
                        .await?
                        .total_rows,
                    0
                );
                active.shutdown(false).await?;
                memory.close().await?;
                drop((active, tree));
                let (mut active, memory, tree) =
                    open(&data, &b, second.clone(), provider.clone()).await?;
                withheld(&asks(&mut active, &provider, owner, "unanswered project B").await?);
                assert!(tree.personal_choice().await?.is_none());
                assert!(
                    active
                        .personal_command(PersonalCommand::On {
                            recipient_shown: true
                        })
                        .await
                        .is_err()
                );
                tree.set_personal(None, on.clone()).await?;
                let records = asks(
                    &mut active,
                    &provider,
                    owner,
                    "same person, another project",
                )
                .await?;
                assert_eq!(active.personal_report().unwrap().state, PersonalState::On);
                let private = &records.iter().find(|r| speaking(r)).unwrap().instructions;
                assert!(private.contains("Personal note: PERSONAL-OWNER"));
                assert!(private.contains("PERSONAL-DREAM"));
                for marker in ["PROJECT-DREAM", "PERSONAL-HABITS", "UNSCOPED", "MISPLACED"] {
                    assert!(!private.contains(marker));
                }
                let records = asks(&mut active, &provider, reader, "store reader").await?;
                let shared = &records.iter().find(|r| speaking(r)).unwrap().instructions;
                assert!(shared.contains("Personal store habits: PERSONAL-HABITS"));
                assert!(!shared.contains("PERSONAL-OWNER"));
                let records = asks(&mut active, &provider, peer, "unrelated").await?;
                withheld(&records);
                tree.set_personal(Some(on.clone()), PersonalChoice::Off)
                    .await?;
                withheld(&asks(&mut active, &provider, owner, "private switch off").await?);
                tree.set_personal(Some(PersonalChoice::Off), on.clone())
                    .await?;

                for action in [
                    Action::Revoke,
                    Action::Replace,
                    Action::Disable(Box::new((tree.clone(), on.clone()))),
                ] {
                    let disabled = matches!(action, Action::Disable(_));
                    *provider.action.lock().unwrap() = Some(action);
                    let _ = active
                        .run_for("change before continuation", Some(owner))
                        .await;
                    let sent = provider.take();
                    let speaks = sent.iter().filter(|r| speaking(r)).collect::<Vec<_>>();
                    assert_eq!(speaks.len(), 1, "a stale continuation left the runtime");
                    assert!(speaks[0].instructions.contains("PERSONAL-OWNER"));
                    withheld(&asks(&mut active, &provider, owner, "unapproved destination").await?);
                    let report = active.personal_report().unwrap().state;
                    if disabled {
                        assert_eq!(report, PersonalState::Off);
                        tree.set_personal(Some(PersonalChoice::Off), on.clone())
                            .await?;
                    } else {
                        assert_eq!(report, PersonalState::NeedsApproval);
                    }
                    provider.approved.store(true, Ordering::Release);
                    provider.replace.store(false, Ordering::Release);
                }
                let records =
                    asks(&mut active, &provider, owner, "read after grants return").await?;
                let final_input = &records.iter().find(|r| speaking(r)).unwrap().instructions;
                assert!(final_input.contains("PERSONAL-OWNER"));
                assert!(!final_input.contains("UNAPPROVED"));
                active.withhold_personal_context();
                withheld(&asks(&mut active, &provider, owner, "third-party client").await?);
                Box::pin(active.dream()).await?;
                withheld(&provider.take());
                assert!(!active.dream_history(None, 1).await?.dreams[0].includes_personal);
                assert_eq!(tree.personal_choice().await?, Some(on));
                active.shutdown(false).await?;
                memory.close().await?;
                Ok::<_, anyhow::Error>(())
            }),
        )
        .await
        .context("timed out observing personal actor routing");
        let mut body = body.and_then(|r| r);
        for options in [&first, &second, &person] {
            body = body.and(test_support::await_managed_quiescence(options).await);
        }
        drop((data, identity));
        state.release(body)
    })
    .await
}

async fn reviewed_dreams(
    active: &mut Harness,
    observer: kuru_memory::project::PersonalAccess,
    owner: &kuru_memory::ActorMemory,
    provider: &Recorder,
    inspection: &kuru_memory::PersonalStore,
) -> Result<()> {
    use crate::{
        CancellationToken, DreamDecision, DreamOutcome, dream::review::decision_tests::stage,
    };
    let token = CancellationToken::new();
    let before = owner.personal_window(&observer, None, 16).await?;
    let original = inspection.revision().await?;
    assert_eq!(before.total_rows, 1);
    let first = Box::pin(stage(active, None)).await?;
    assert!(first.proposed.as_ref().unwrap().includes_personal);
    assert!(!format!("{first:?}").contains("PERSONAL-DREAM"));
    let requests = provider.take();
    assert_eq!(
        requests
            .iter()
            .filter(|r| r.instructions.contains("PERSONAL-OWNER"))
            .count(),
        1
    );
    assert_eq!(
        owner.personal_window(&observer, None, 16).await?.total_rows,
        1
    );
    active.release_personal().await?;
    provider.approved.store(false, Ordering::Release);
    let (reached, release) = active.pause_before_next_dream_abandon();
    let mut rejecting = Box::pin(active.decide_dream(DreamDecision::Reject(first.clone()), &token));
    tokio::select! {
        result = reached => result.context("rejection did not reach project dispatch")?,
        early = &mut rejecting => anyhow::bail!("personal rejection failed: {early:?}"),
    }
    drop((rejecting, release));
    assert_eq!(active.settle_dream_decision().await?, DreamOutcome::Refused);
    provider.approved.store(true, Ordering::Release);
    let refused = Box::pin(active.decide_dream(DreamDecision::Accept(first.clone()), &token))
        .await
        .expect_err("approval cannot restore the rejected half of a dream");
    assert!(
        refused
            .to_string()
            .contains("personal dream already rejected")
    );
    provider.approved.store(false, Ordering::Release);
    assert_eq!(
        Box::pin(active.decide_dream(DreamDecision::Reject(first), &token)).await?,
        DreamOutcome::Rejected
    );
    provider.approved.store(true, Ordering::Release);
    assert!(active.resolve("Observer").is_err());
    assert_eq!(inspection.revision().await?, original);
    assert_eq!(
        owner.personal_window(&observer, None, 16).await?.total_rows,
        1
    );
    let second = Box::pin(stage(active, None)).await?;
    provider.take();
    assert_eq!(
        Box::pin(active.decide_dream(DreamDecision::Accept(second), &token)).await?,
        DreamOutcome::Accepted
    );
    assert!(active.resolve("Observer").is_ok());
    let latest = active.dream_history(None, 1).await?.dreams.remove(0);
    assert!(latest.includes_personal && latest.undo_available);
    let after = owner.personal_window(&observer, None, 16).await?;
    let published = inspection.revision().await?;
    assert_ne!(published, original);
    assert_eq!(after.total_rows, 2);
    let location = kuru_core::DurableLocation::Notes {
        layout: &kuru_core::MemoryLayout::Reference {},
        owner: owner.grant().request().actor,
    };
    let record = inspection.latest(owner.grant().mode(), location, 1).await?;
    assert!(
        matches!(record.rows[0].derived.as_deref(), Some(kuru_memory::DerivedRecord::Episode {session, history, ..})
        if session == &active.session.id && history.history_scope == active.scope)
    );
    assert!(
        after
            .messages
            .iter()
            .any(|m| m.role == "dream" && m.plain_text() == Some("PERSONAL-DREAM"))
    );
    assert_eq!(
        Box::pin(active.decide_dream(DreamDecision::Undo(latest), &token)).await?,
        DreamOutcome::Undone
    );
    assert!(active.resolve("Observer").is_err());
    let undone = owner.personal_window(&observer, None, 16).await?;
    assert_eq!(inspection.revision().await?, published);
    assert_eq!(after.messages, undone.messages);
    assert!(provider.take().is_empty());
    // Only the original note and its first episode now qualify, with no
    // new private rows from which another episode could be fabricated.
    provider.reroute_digest.store(true, Ordering::Release);
    assert!(Box::pin(active.dream()).await.is_err());
    assert!(provider.replace.swap(false, Ordering::AcqRel));
    provider.take();
    active.reconcile().await?;
    assert_eq!(inspection.revision().await?, published);
    // Another writer can change personal memory while the answer is pending.
    let actor = owner.grant().request().actor;
    let writer = active
        .actor_memory(&active.memory, actor, ActorPhase::Speak)
        .await?
        .authored(&kuru_memory::Writer::Part {
            id: actor.into(),
            member: None,
            instruction_sha256: "f".repeat(64),
        })?;
    provider.hold_digest.store(true, Ordering::Release);
    let (digest, written) = tokio::join!(Box::pin(stage(active, None)), async {
        provider.digest_entered.notified().await;
        let written = writer
            .remember_personal(&observer, Some("habits"), "PERSONAL-HABITS")
            .await;
        provider.digest_released.notify_one();
        written
    });
    written?;
    let digest = digest?;
    assert!(digest.proposed.as_ref().unwrap().includes_personal);
    let published = inspection.revision().await?;
    let requests = provider.take();
    let request = requests
        .iter()
        .find(|r| r.instructions.contains("Phase: dream digest"))
        .context("personal digest")?;
    assert_eq!(request.messages.len(), 1);
    let input = request.messages[0].text_projection();
    assert!(
        request.tools.is_empty()
            && input.contains("PERSONAL-OWNER")
            && input.contains("PERSONAL-DREAM")
    );
    assert!(!input.contains("PERSONAL-HABITS") && !input.contains("PROJECT-DREAM"));
    assert_eq!(inspection.revision().await?, published);
    assert_eq!(
        Box::pin(active.decide_dream(DreamDecision::Accept(digest), &token)).await?,
        DreamOutcome::Accepted
    );
    let latest = active.dream_history(None, 1).await?.dreams.remove(0);
    assert!(latest.undo_available && active.resolve("Mapper").is_ok());
    assert_eq!(
        owner.personal_window(&observer, None, 16).await?.total_rows,
        3
    );
    let projected = active
        .memory
        .for_actor(digest_profile(true).grant(owner.grant().request())?.into())?;
    let window = projected.personal_window(&observer, None, 16).await?;
    assert_eq!(window.total_rows, 1);
    assert_eq!(window.messages[0].plain_text(), Some("PERSONAL-DIGEST"));
    let page = inspection.latest(owner.grant().mode(), location, 3).await?;
    assert!(page.rows.iter().any(|row| matches!(row.derived.as_deref(),
        Some(kuru_memory::DerivedRecord::Digest { direct, .. }) if direct.len() == 2)));
    assert_eq!(
        Box::pin(active.decide_dream(DreamDecision::Undo(latest), &token)).await?,
        DreamOutcome::Undone
    );
    assert_eq!(
        projected
            .personal_window(&observer, None, 16)
            .await?
            .messages,
        window.messages
    );
    observer.close().await
}

#[tokio::test]
async fn shutdown_releases_a_private_draft_even_when_authority_is_withdrawn() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let state = test_support::tempdir()?.with_depth_budget(12);
        let root = tempfile::tempdir()?;
        let data = Arc::new(Directory::ensure_private(state.path())?);
        let identity = PersonalIdentity::initialize(data.clone()).await?;
        let options = |scope| test_support::warmed_open_options(data.path().to_owned(), scope);
        let personal = options(identity.scope().into()).await?;
        let project = options(crate::project_scope(root.path())?).await?;
        let body = tokio::time::timeout(
            test_support::fixture_deadline(3, 4),
            Box::pin(async {
                let (mut active, memory, tree) = open(
                    &data,
                    root.path(),
                    project.clone(),
                    Arc::new(Recorder::new()?),
                )
                .await?;
                let selected = tree.prepare_personal(None).await?;
                let on = PersonalChoice::On(selected.clone());
                tree.set_personal(None, on.clone()).await?;
                active
                    .prepare_personal(&crate::CancellationToken::new())
                    .await?;
                let private = active
                    .active_personal()
                    .context("personal writer not admitted")?;
                let candidate = active.memory.begin_candidate("dream").await?;
                let branch = candidate.branch().to_owned();
                let draft = private.access.begin_dream(&candidate).await?;
                active.pending_candidate = Some(candidate);
                active.companion = Some(Box::new(crate::dream::Companion::Writing(draft)));
                tree.set_personal(Some(on.clone()), PersonalChoice::Off)
                    .await?;

                // No authorization to discard private work. Even while the old
                // harness is retained its writer must no longer keep an owner up.
                assert!(active.shutdown(false).await.is_err());
                test_support::await_managed_quiescence(&personal).await?;
                let status = memory.candidate_ref_status(&branch).await?;
                assert!(status.head.is_some());
                drop((active, private));
                memory.close().await?;
                test_support::await_managed_quiescence(&project).await?;

                tree.set_personal(Some(PersonalChoice::Off), on).await?;
                let fresh = MemoryStore::open_managed_observed(
                    project.clone(),
                    root.path().canonicalize()?,
                    project.supervisor.clone().context("fixture supervisor")?,
                )
                .1
                .await?;
                fresh
                    .abandon_candidate_ref(
                        &branch,
                        &status.base.context("missing base")?,
                        &status.head.context("missing head")?,
                    )
                    .await?;
                fresh.close().await
            }),
        )
        .await
        .context("shutdown with a withheld private draft stalled")
        .and_then(|r| r);
        let body = body.and(test_support::await_managed_quiescence(&project).await);
        let body = body.and(test_support::await_managed_quiescence(&personal).await);
        drop((data, identity));
        state.release(body)
    })
    .await
}
