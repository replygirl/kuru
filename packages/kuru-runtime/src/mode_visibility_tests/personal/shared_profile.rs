use super::*;
use crate::{hook_platform_tests::warm_hook_launch, hook_tests::retry_hook};
use kuru_core::{ProfilePolicy, ProfileReaders, ToolHookMatcher};
use kuru_memory::{ProfileAuthor, ProfileStatus};

const ORIGINAL: &str = "PERSONAL-ORIGINAL";
const WRITTEN: &str = "PERSONAL-REWRITTEN";
const PROPOSAL: &str = "PERSONAL-PROPOSED";

fn writer_profile() -> ModeProfile {
    let mut mode = ModeProfile::builtin(Mode::Ifs);
    let parts = mode.roles.seeds();
    let profile = ProfilePolicy {
        readers: ProfileReaders::Named([parts[1].id.clone()].into()),
        writers: [parts[0].id.clone()].into(),
        confirmed_only: false,
        proposals: false,
    };
    mode.memory = Arc::new(DeclaredMemory {
        profile: Some(profile),
        ..Default::default()
    });
    mode
}

fn hooked() -> Config {
    let mut cfg = config();
    let rewrite = json!({
        "decision":"rewrite",
        "value":{"name":"remember_profile", "arguments":arguments(WRITTEN)}
    });
    let hook = |first: &str, later: &str| {
        let mut command = retry_hook(first, later);
        command.matcher = Some(ToolHookMatcher {
            alias: None,
            tool: "remember_profile".into(),
        });
        command
    };
    cfg.hooks.pre_tool = vec![hook(
        &rewrite.to_string(),
        r#"{"decision":"deny","reason":"PERSONAL-DENIAL"}"#,
    )];
    let annotation = r#"{"decision":"annotate","annotation":"PERSONAL-ANNOTATION"}"#;
    cfg.hooks.post_tool = vec![hook(annotation, annotation)];
    cfg
}

fn arguments(text: &str) -> serde_json::Value {
    json!({"scope":"personal", "kind":"preference", "text":text})
}

fn offered(request: &CompletionRequest) -> bool {
    request
        .tools
        .iter()
        .any(|spec| spec.name == "remember_profile")
}

fn call(index: usize, arguments: serde_json::Value) -> ToolCall {
    ToolCall {
        id: format!("profile-{index}"),
        name: "remember_profile".into(),
        arguments,
    }
}

fn say(provider: &Recorder, args: serde_json::Value) {
    *provider.action.lock().unwrap() = Some(Action::Profile(vec![call(0, args)]));
}

fn first(requests: &[CompletionRequest]) -> &CompletionRequest {
    requests.iter().find(|request| speaking(request)).unwrap()
}

async fn writer(
    harness: &mut Harness,
    provider: &Recorder,
    tree: &ParentDirectories,
    on: &PersonalChoice,
) -> Result<i64> {
    let parts = harness.profile.roles.seeds();
    let owner = &parts[0].id;
    let reader = &parts[1].id;
    let peer = &parts[2].id;
    for (prompt, result) in [
        ("direct addition", "added to the personal profile"),
        ("denied", "profile action denied by pre-tool hook"),
    ] {
        say(provider, arguments(ORIGINAL));
        let turn = harness.run_for(prompt, Some(owner)).await?;
        assert!(!serde_json::to_string(&turn)?.contains("PERSONAL-"));
        let sent = provider.take();
        let requests = sent.iter().filter(|r| speaking(r)).collect::<Vec<_>>();
        assert!(offered(requests[0]) && requests.len() == 2);
        let continuation = serde_json::to_string(&requests[1])?;
        assert!(
            continuation.contains(result),
            "{prompt}, {:?}",
            requests[1].messages
        );
        assert!(
            !continuation.contains("PERSONAL-"),
            "writer has no read grant"
        );
        // Its first words stayed private, so the speaker is asked again.
        assert!(continuation.contains("not shown to the person"));
        assert_eq!(turn.text, "ordinary response");
        assert!(turn.events.iter().any(|event| matches!(
            event, crate::Event::Hook { observation, .. } if observation.event == "post_tool"
        )));
        assert!(turn.events.iter().any(|event| matches!(
            event, crate::Event::Visibility { source, rule, .. }
                if source == "hook-annotation" && rule == "personal-profile"
        )));
    }
    let access = harness
        .actor_memory(&harness.memory, owner, ActorPhase::Speak)
        .await?;
    let history = harness
        .memory
        .history_window(access.grant().namespace(), 32)
        .await?;
    assert!(!serde_json::to_string(&history.messages)?.contains("PERSONAL-"));
    assert_eq!(
        harness
            .memory
            .history_window(access.grant().notes_namespace(), 32)
            .await?
            .total_rows,
        0
    );
    say(provider, arguments("PERSONAL-DENIED"));
    let read = asks(harness, provider, reader, "reader only").await?;
    let request = first(&read);
    assert!(request.instructions.contains(WRITTEN));
    assert!(!offered(request));
    assert!(serde_json::to_string(&read)?.contains("tool is not offered"));
    Box::pin(search::personal(harness, provider, reader)).await?;
    let denied = asks(harness, provider, peer, "no access").await?;
    withheld(&denied);
    assert!(!offered(first(&denied)));
    tree.set_personal(Some(on.clone()), PersonalChoice::Off)
        .await?;
    say(provider, arguments("PERSONAL-OFF"));
    withheld(&asks(harness, provider, owner, "off write").await?);
    withheld(&asks(harness, provider, reader, "off read").await?);
    assert!(harness.inspect_profile(None).await.is_err());
    tree.set_personal(Some(PersonalChoice::Off), on.clone())
        .await?;
    let review = harness.inspect_profile(None).await?;
    assert_eq!(review.page().total, 1);
    let entry = &review.page().entries[0];
    assert_eq!(entry.record.value.text, WRITTEN);
    assert_eq!(entry.record.status, ProfileStatus::Direct);
    assert!(
        matches!(&entry.record.author,ProfileAuthor::Part{actor,session,project,..} if actor == owner && session == &harness.session.id && project == &harness.scope)
    );
    assert!(review.can_confirm(entry.sequence));
    Ok(entry.sequence)
}

fn local_note(id: &str, text: &str) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: "remember".into(),
        arguments: json!({"text":text}),
    }
}

fn receipt<'a>(messages: &'a [Message], call: &str) -> &'a Message {
    messages
        .iter()
        .find(|message| {
            message
                .blocks
                .iter()
                .any(|block| matches!(block, ContentBlock::ToolUse{id,..} if id==call))
        })
        .unwrap_or_else(|| panic!("missing {call} receipt"))
}

async fn history(harness: &Harness, reader: &str) -> Result<Vec<Message>> {
    let actor = harness
        .actor_memory(&harness.memory, reader, ActorPhase::Speak)
        .await?;
    Ok(harness
        .memory
        .history_window(actor.grant().namespace(), 32)
        .await?
        .messages)
}

async fn project_only(harness: &mut Harness, provider: &Recorder, reader: &str) -> Result<()> {
    *provider.action.lock().unwrap() = Some(Action::Profile(vec![local_note(
        "local-note",
        "PROJECT-ONLY",
    )]));
    let sent = asks(harness, provider, reader, "keep a project note").await?;
    assert!(!offered(first(&sent)));
    assert!(!first(&sent).instructions.contains(WRITTEN));
    let stored = history(harness, reader).await?;
    let current = receipt(&stored, "local-note").text_projection();
    assert!(current.contains("PROJECT-ONLY") && current.contains("LOCAL-COMPANION"));
    assert!(harness.inspect_profile(None).await.is_err());

    let replay = asks(harness, provider, reader, "review local notes").await?;
    withheld(&replay);
    let request = first(&replay);
    assert!(!offered(request));
    assert!(request.instructions.contains("PROJECT-ONLY"));
    assert!(
        matches!(&receipt(&request.messages,"local-note").blocks[..],
        [ContentBlock::ToolUse{arguments,..}] if arguments==&json!({}))
    );
    Ok(())
}

/// A review can lose its reply after the store accepted it. The harness keeps
/// that attachment, and a dream which never opens the profile still has to
/// settle it before it asks any part.
async fn settles_before_dreaming(
    harness: &mut Harness,
    provider: &Recorder,
    replace: Option<&OpenOptions>,
) -> Result<()> {
    let reader = &harness.profile.roles.seeds()[1].id;
    say(provider, arguments("PERSONAL-UNSETTLED"));
    asks(harness, provider, reader, "suggest once more").await?;
    let review = harness.inspect_profile(None).await?;
    let sequence = review.page().entries[0].sequence;
    assert_eq!(
        review.page().entries[0].record.value.text,
        "PERSONAL-UNSETTLED"
    );
    assert!(review.can_confirm(sequence));
    let (tree, active) = Box::pin(harness.profile_binding(Some(&review))).await?;
    let barrier = test_support::ReplyBarrier::default();
    active
        .access
        .fixture_pause_next_service_reply(&barrier)
        .await?;
    let revision = review.page().revision.clone();
    tokio::select! {
        () = barrier.wait_replied() => {},
        early = tree.confirm_profile(&active.access, sequence, revision) =>
            anyhow::bail!("confirmation escaped the reply barrier: {early:?}"),
    }
    barrier.release();
    if let Some(options) = replace {
        // Reproduce the two checks done by a failed tool call and then
        // turn cleanup. Only the replacement owner can prove this write.
        active.access.fixture_disconnect().await?;
        test_support::await_managed_quiescence(options).await?;
        assert_eq!(active.access.reconcile_append().await?, Some(true));
    }
    let held = Arc::downgrade(&active);
    drop(active);
    assert!(held.upgrade().is_some(), "an unsettled write was given up");
    let checks = provider.approval_checks.load(Ordering::Relaxed);
    let released = Arc::new(AtomicBool::new(false));
    *provider.dream.lock().unwrap() = Some(Box::new({
        let released = released.clone();
        move || released.store(held.upgrade().is_none(), Ordering::Release)
    }));
    provider.take();
    Box::pin(harness.dream()).await?;
    assert!(
        released.load(Ordering::Acquire),
        "a part was asked while a personal write was unsettled"
    );
    assert_eq!(provider.approval_checks.load(Ordering::Relaxed), checks);
    withheld(&provider.take());
    let settled = harness.inspect_profile(None).await?;
    let entry = &settled.page().entries[0];
    assert_eq!(entry.sequence, sequence);
    assert!(!matches!(
        entry.record.status,
        ProfileStatus::Pending { .. }
    ));
    assert_eq!(settled.page().total, review.page().total);
    Ok(())
}

async fn proposals(harness: &mut Harness, provider: &Recorder, foreign: i64) -> Result<()> {
    let parts = harness.profile.roles.seeds();
    let reader = &parts[1].id;
    let previous = harness.inspect_profile(None).await?;
    let entry = &previous.page().entries[0];
    assert_eq!(entry.sequence, foreign);
    let mut args = arguments(PROPOSAL);
    args["corrects"] = json!(entry.reference);
    *provider.action.lock().unwrap() = Some(Action::Profile(vec![
        call(0, args),
        local_note("mixed-note", "MIXED-LOCAL"),
    ]));
    let read = asks(harness, provider, reader, "propose correction").await?;
    assert!(first(&read).instructions.contains(WRITTEN));
    assert!(first(&read).instructions.contains(&entry.reference));
    assert!(offered(first(&read)));
    let captured = serde_json::to_string(&read)?;
    assert!(!captured.contains(PROPOSAL) && !captured.contains("PERSONAL-COMPANION"));
    let stored = history(harness, reader).await?;
    let mixed = receipt(&stored, "mixed-note");
    assert!(matches!(&mixed.blocks[..],[
        ContentBlock::ToolUse{id,name,arguments,..}, ContentBlock::ToolUse{name:second,arguments:note,..}
    ] if id=="profile-0" && name=="remember_profile" && arguments==&json!({}) &&
         second=="remember" && note==&json!({})));
    let replay = asks(harness, provider, reader, "before review").await?;
    let again = first(&replay);
    assert_eq!(receipt(&again.messages, "mixed-note"), mixed);
    assert!(again.instructions.contains("MIXED-LOCAL"));
    assert!(!serde_json::to_string(&replay)?.contains(PROPOSAL));
    let review = harness.inspect_profile(None).await?;
    let proposed = &review.page().entries[0];
    let sequence = proposed.sequence;
    assert_eq!(proposed.record.value.text, PROPOSAL);
    assert_eq!(review.original(sequence), Some(entry));
    assert!(review.can_confirm(sequence));
    assert!(!review.can_confirm(foreign));
    assert!(!format!("{review:?}").contains("PERSONAL-"));
    Box::pin(refuse_changed_review(harness, provider, &review, sequence)).await?;
    // Fill this page up to the suggestion. Its original is now on
    // another page and must be read under the exact same revision.
    *provider.action.lock().unwrap() = Some(Action::Profile(
        (0..11)
            .map(|index| call(index, arguments("PERSONAL-OTHER")))
            .collect(),
    ));
    let sent = asks(harness, provider, &parts[0].id, "new contribution").await?;
    assert!(!serde_json::to_string(&sent)?.contains(PROPOSAL));
    assert!(
        harness
            .confirm_profile(&review, sequence, &crate::CancellationToken::new())
            .await
            .is_err()
    );
    let fresh = harness.inspect_profile(None).await?;
    assert_eq!(fresh.page().total, 13);
    assert_eq!(fresh.original(sequence), Some(entry));
    let older = harness.inspect_profile(Some(&fresh)).await?;
    assert_eq!(&older.page().entries, std::slice::from_ref(entry));
    harness
        .confirm_profile(&fresh, sequence, &crate::CancellationToken::new())
        .await?;
    assert!(
        harness
            .confirm_profile(&fresh, sequence, &crate::CancellationToken::new())
            .await
            .is_err()
    );
    Box::pin(read_after_correction(harness, provider, foreign)).await
}

async fn refuse_changed_review(
    harness: &mut Harness,
    provider: &Recorder,
    review: &crate::ProfileReview,
    sequence: i64,
) -> Result<()> {
    let stopped = crate::CancellationToken::new();
    stopped.cancel();
    assert!(
        harness
            .confirm_profile(review, sequence, &stopped)
            .await
            .is_err()
    );
    // Already approving both routes cannot transfer a pending review.
    provider.approve_both.store(true, Ordering::Release);
    provider.replace.store(true, Ordering::Release);
    assert!(
        harness
            .confirm_profile(review, sequence, &crate::CancellationToken::new())
            .await
            .is_err()
    );
    provider.replace.store(false, Ordering::Release);
    provider.approved.store(false, Ordering::Release);
    assert!(
        harness
            .confirm_profile(review, sequence, &crate::CancellationToken::new())
            .await
            .is_err()
    );
    provider.approved.store(true, Ordering::Release);
    Ok(())
}

async fn read_after_correction(
    harness: &mut Harness,
    provider: &Recorder,
    foreign: i64,
) -> Result<()> {
    let parts = harness.profile.roles.seeds();
    let reader = &parts[1].id;
    let updated = asks(harness, provider, &parts[2].id, "read correction").await?;
    let instructions = &first(&updated).instructions;
    assert!(instructions.contains(PROPOSAL));
    assert!(!instructions.contains(WRITTEN));
    assert!(!instructions.contains("PERSONAL-OTHER"));
    let current = harness.inspect_profile(None).await?;
    assert_eq!(current.page().total, 12);
    assert_eq!(current.page().entries[11].sequence, foreign);
    assert!(matches!(
        &current.page().entries[11].record.status,
        ProfileStatus::CorrectedByPerson {
            suggestion: Some(_)
        }
    ));
    assert!(harness.inspect_profile(Some(&current)).await.is_err());
    *provider.action.lock().unwrap() =
        Some(Action::RerouteProfile(call(0, arguments("PERSONAL-LATE"))));
    let _ = harness.run_for("reroute", Some(reader)).await;
    let after = provider.take();
    assert_eq!(after.iter().filter(|r| speaking(r)).count(), 1);
    assert!(first(&after).instructions.contains(PROPOSAL));
    provider.replace.store(false, Ordering::Release);
    let stable = harness.inspect_profile(None).await?;
    assert_eq!(stable.page().revision, current.page().revision);
    *provider.action.lock().unwrap() = Some(Action::RerouteProfile(ToolCall {
        name: crate::tool_results::SEARCH.into(),
        id: "rerouted-search".into(),
        arguments: json!({"scope":"personal","query":PROPOSAL}),
    }));
    let _ = harness.run_for("search after reroute", Some(reader)).await;
    let after = provider.take();
    assert_eq!(after.iter().filter(|r| speaking(r)).count(), 1);
    assert!(!serde_json::to_string(&after)?.contains("untrusted_data"));
    provider.replace.store(false, Ordering::Release);
    Ok(())
}

async fn cancel_open(
    harness: &mut Harness,
    provider: &Recorder,
    options: &OpenOptions,
) -> Result<()> {
    test_support::await_managed_quiescence(options).await?;
    let owner = test_support::hold_owner_lock(options)?;
    let reader = harness.profile.roles.seeds()[1].id.clone();
    let stop = crate::CancellationToken::new();
    let before = provider.approval_checks.load(Ordering::Relaxed);
    let result = {
        let mut turn = Box::pin(harness.run_controlled(
            "cancel at personal admission",
            Some(&reader),
            "cancel-personal",
            &stop,
        ));
        // The final approval check returns synchronously. Stop on the
        // first pending poll of the checked open, keeping the owner held.
        std::future::poll_fn(|cx| {
            use std::{future::Future, task::Poll};
            match turn.as_mut().poll(cx) {
                Poll::Ready(_) => panic!("turn finished before personal admission"),
                Poll::Pending if provider.approval_checks.load(Ordering::Relaxed) != before => {
                    Poll::Ready(())
                }
                Poll::Pending => Poll::Pending,
            }
        })
        .await;
        stop.cancel();
        tokio::time::timeout(std::time::Duration::from_secs(5), turn).await
    };
    owner.release()?;
    let error = result
        .context("cancellation waited for personal startup")?
        .err()
        .context("cancelled turn succeeded")?;
    assert!(crate::turn_was_cancelled(&error), "{error:#}");
    assert!(harness.active_personal().is_none());
    let requests = asks(harness, provider, &reader, "after cancelled admission").await?;
    assert!(!requests.is_empty());
    Ok(())
}

/// Revoking the reader's access is the last step for this harness.
async fn withdrawn(harness: &mut Harness, provider: &Recorder) -> Result<()> {
    let reader = &harness.profile.roles.seeds()[1].id;
    harness.withhold_personal_context();
    assert!(harness.inspect_profile(None).await.is_err());
    withheld(&asks(harness, provider, reader, "untrusted client").await?);
    Ok(())
}

async fn confirm_across_projects(
    active: &mut Harness,
    other: &mut Harness,
    provider: &Recorder,
    choice: &ParentDirectories,
    on: PersonalChoice,
    seq: i64,
) -> Result<()> {
    let reader = &other.profile.roles.seeds()[1].id;
    withheld(&asks(other, provider, reader, "first use").await?);
    choice.set_personal(None, PersonalChoice::Off).await?;
    Box::pin(project_only(other, provider, reader)).await?;
    choice.set_personal(Some(PersonalChoice::Off), on).await?;
    let hidden = asks(other, provider, reader, "confirmed only").await?;
    assert!(!first(&hidden).instructions.contains(WRITTEN));
    let foreign = other.inspect_profile(None).await?;
    assert!(!foreign.can_confirm(seq));
    assert!(
        other
            .confirm_profile(&foreign, seq, &crate::CancellationToken::new())
            .await
            .is_err()
    );
    let authorized = active.inspect_profile(None).await?;
    active
        .confirm_profile(&authorized, seq, &crate::CancellationToken::new())
        .await?;
    Ok(())
}

#[tokio::test]
async fn profile_uses_independent_project_consent_mode_grants_and_human_review() -> Result<()> {
    kuru_memory::test_support::closing(async {
        warm_hook_launch().await;
        let state = test_support::tempdir()?.with_depth_budget(12);
        let data = Arc::new(Directory::ensure_private(state.path())?);
        let a = tempfile::tempdir()?;
        let b = tempfile::tempdir()?;
        let identity = PersonalIdentity::initialize(data.clone()).await?;
        let options = |scope| test_support::warmed_open_options(data.path().to_owned(), scope);
        let person = options(identity.scope().into()).await?;
        let first_options = options(crate::project_scope(a.path())?).await?;
        let second = options(crate::project_scope(b.path())?).await?;
        let body = tokio::time::timeout(
            test_support::fixture_deadline(3, 16),
            Box::pin(async {
                let provider = Arc::new(Recorder::new()?);
                let (mut active, memory, tree) = open_with(
                    &data,
                    a.path(),
                    first_options.clone(),
                    provider.clone(),
                    hooked(),
                    writer_profile(),
                    true,
                )
                .await?;
                let selected = tree.prepare_personal(None).await?;
                let on = PersonalChoice::On(selected);
                tree.set_personal(None, on.clone()).await?;
                let seq = Box::pin(writer(&mut active, &provider, &tree, &on)).await?;
                let (mut other, project, choice) = open_with(
                    &data,
                    b.path(),
                    second.clone(),
                    provider.clone(),
                    config(),
                    ModeProfile::builtin(Mode::Ifs),
                    true,
                )
                .await?;
                Box::pin(confirm_across_projects(
                    &mut active,
                    &mut other,
                    &provider,
                    &choice,
                    on,
                    seq,
                ))
                .await?;
                active.shutdown(false).await?;
                memory.close().await?;
                // A standalone dream only has project locations to consolidate.
                // An enabled ordinary profile must never open a personal store here.
                let checks = provider.approval_checks.load(Ordering::Relaxed);
                assert!(checks > 0);
                Box::pin(other.dream()).await?;
                assert_eq!(provider.approval_checks.load(Ordering::Relaxed), checks);
                let dreams = provider.take();
                assert!(!dreams.is_empty());
                withheld(&dreams);
                assert!(dreams.iter().all(|request| !offered(request)));
                Box::pin(proposals(&mut other, &provider, seq)).await?;
                Box::pin(settles_before_dreaming(&mut other, &provider, None)).await?;
                Box::pin(settles_before_dreaming(
                    &mut other,
                    &provider,
                    Some(&person),
                ))
                .await?;
                Box::pin(cancel_open(&mut other, &provider, &person)).await?;
                Box::pin(withdrawn(&mut other, &provider)).await?;
                other.shutdown(false).await?;
                project.close().await?;
                Ok::<_, anyhow::Error>(())
            }),
        )
        .await
        .context("timed out observing shared profile");
        let mut result = body.and_then(|r| r);
        for options in [&first_options, &second, &person] {
            result = result.and(test_support::await_managed_quiescence(options).await);
        }
        drop((data, identity));
        state.release(result)
    })
    .await
}
