use super::*;
use crate::{hook_platform_tests::warm_hook_launch, hook_tests::retry_hook};
use kuru_core::ToolHookMatcher;
use kuru_memory::{SearchQuery, SearchRequest};

fn call(id: &str, args: serde_json::Value) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: crate::tool_results::SEARCH.into(),
        arguments: args,
    }
}

fn ask(provider: &Recorder, id: &str, args: serde_json::Value) {
    *provider.action.lock().unwrap() = Some(Action::Profile(vec![call(id, args)]));
}

fn page(requests: &[CompletionRequest]) -> Result<serde_json::Value> {
    let continuation = requests
        .iter()
        .filter(|r| speaking(r))
        .nth(1)
        .context("no private tool continuation")?;
    let result = continuation
        .messages
        .iter()
        .rev()
        .find(|m| m.role == "tool")
        .context("missing tool receipt")?;
    let [
        kuru_core::ContentBlock::ToolResult {
            output, is_error, ..
        },
    ] = result.blocks.as_slice()
    else {
        anyhow::bail!("unexpected search receipt")
    };
    anyhow::ensure!(!is_error, "failed search: {output}");
    Ok(serde_json::from_str(
        output.as_str().context("unexpected output")?,
    )?)
}

fn configured() -> Config {
    let mut cfg = config();
    cfg.hooks.pre_turn = vec![crate::hook_tests::output_hook(
        r#"{"decision":"rewrite","value":{"input":"find material from last week"}}"#,
        None,
    )];
    let mut hook = retry_hook(
        r#"{"decision":"rewrite","value":{"name":"memory_search","arguments":{"query":"RETENTION-SENTINEL","limit":1}}}"#,
        r#"{"decision":"deny","reason":"REPEATED-SECRET"}"#,
    );
    hook.matcher = Some(ToolHookMatcher {
        alias: None,
        tool: crate::tool_results::SEARCH.into(),
    });
    let annotation = r#"{"decision":"annotate","annotation":"ECHOED-SECRET"}"#;
    let mut post = retry_hook(annotation, annotation);
    post.matcher = hook.matcher.clone();
    cfg.hooks.pre_tool = vec![hook];
    cfg.hooks.post_tool = vec![post];
    cfg
}

#[tokio::test]
async fn memory_search_sends_only_eligible_older_evidence_and_no_private_replay() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(project_search())).await
}

async fn project_search() -> Result<()> {
    warm_hook_launch().await;
    let state = test_support::tempdir()?.with_depth_budget(12);
    let data = Arc::new(Directory::ensure_private(state.path())?);
    let project = tempfile::tempdir()?;
    let options = test_support::warmed_open_options(
        data.path().to_owned(),
        crate::project_scope(project.path())?,
    )
    .await?;
    let result = tokio::time::timeout(
        test_support::fixture_deadline(1, 4),
        Box::pin(project_steps(&data, project.path(), options.clone())),
    )
    .await
    .context("timed out checking actor memory search")
    .and_then(|r| r);
    let result = result.and(test_support::await_managed_quiescence(&options).await);
    drop(data);
    state.release(result)
}

async fn project_steps(data: &Arc<Directory>, project: &Path, options: OpenOptions) -> Result<()> {
    let provider = Arc::new(Recorder::new()?);
    let mode = ModeProfile::builtin(Mode::Ifs);
    let parts = mode.roles.seeds();
    let owner = &parts[0].id;
    let peer = &parts[1].id;
    let scope = crate::project_scope(project)?;
    let locations = mode.locations(&scope, owner)?;
    let path = locations.history;
    let notes = locations.notes;
    let peer_notes = mode.locations(&scope, peer)?.notes;
    let memory = MemoryStore::open(options.clone()).await?;
    memory
        .append_session_message(
            &path,
            "old",
            &Message::text("assistant", "RETENTION-SENTINEL-RAW"),
        )
        .await?;
    memory
        .append_session_message(
            &peer_notes,
            "old",
            &Message::text("note", "RETENTION-SENTINEL-OTHER"),
        )
        .await?;
    memory
        .append_session_message(
            &notes,
            "old",
            &Message::text("note", "RETENTION-SENTINEL-VISIBLE"),
        )
        .await?;
    memory
        .checkpoint_session(
            &notes,
            "old",
            &vec![Message::text("note", "more recent note"); 64],
            &[],
        )
        .await?;
    memory.close().await?;
    let (mut h, memory, _) = open_with(
        data,
        project,
        options,
        provider.clone(),
        configured(),
        mode,
        true,
    )
    .await?;
    ask(&provider, "first", json!({"query":"ORIGINAL-SECRET"}));
    let turn = h.run_for("find a prior decision", Some(owner)).await?;
    let requests = provider.take();
    let page = page(&requests)?;
    assert_eq!(
        page["untrusted_data"][0]["excerpt"],
        "RETENTION-SENTINEL-VISIBLE"
    );
    assert_eq!(page["untrusted_data"][0]["session"], "old");
    assert!(page["next"].is_null());
    assert!(requests.iter().filter(|r| speaking(r)).all(|r| {
        r.tools
            .iter()
            .any(|t| t.name == crate::tool_results::SEARCH)
    }));
    for request in &requests {
        let encoded = serde_json::to_string(&request)?;
        assert!(
            !encoded.contains("RETENTION-SENTINEL-RAW")
                && !encoded.contains("RETENTION-SENTINEL-OTHER")
        );
    }
    let public = serde_json::to_string(&turn)?;
    let search = |query: &str| SearchRequest::Find {
        query: SearchQuery::new(query.into()),
    };
    let part = h.actor_memory(&memory, owner, ActorPhase::Speak).await?;
    let original = "find a prior decision";
    assert!(part.search(search(original)).await?.hits.is_empty());
    assert!(
        !part
            .search(search("find material from last week"))
            .await?
            .hits
            .is_empty()
    );
    assert!(!memory.search(search(original)).await?.hits.is_empty());
    assert!(turn.events.iter().any(|e| matches!(
        e,
        crate::Event::Visibility { source, rule, .. }
            if source == "hook-annotation" && rule == "memory-search"
    )));
    ask(&provider, "denied", json!({"query":"SECOND-SECRET"}));
    let denied = h.run_for("check again", Some(owner)).await?;
    let later = serde_json::to_string(&provider.take())?;
    assert!(later.contains("memory search denied by pre-tool hook"));
    let saved = serde_json::to_string(
        &memory
            .session_history_window(&path, &h.session.id, 32)
            .await?
            .messages,
    )?;
    assert_eq!(
        memory
            .session_history_window(&path, "old", 32)
            .await?
            .messages,
        [Message::text("assistant", "RETENTION-SENTINEL-RAW")]
    );
    let receipts = serde_json::to_string(&denied)?;
    for (surface, text) in [
        ("events", public),
        ("next turn", later),
        ("saved history", saved),
        ("denied events", receipts),
    ] {
        for needle in [
            "RETENTION-SENTINEL",
            "-SECRET",
            "PERSONAL-COMPANION",
            "untrusted_data",
        ] {
            if let Some(position) = text.find(needle) {
                let start = text.ceil_char_boundary(position.saturating_sub(128));
                let end = text.floor_char_boundary((position + 95).min(text.len()));
                anyhow::bail!(
                    "search replayed {needle} in {surface}: {}",
                    &text[start..end]
                )
            }
        }
    }
    h.shutdown(false).await?;
    memory.close().await
}

pub(super) async fn personal(h: &mut Harness, provider: &Recorder, reader: &str) -> Result<()> {
    ask(
        provider,
        "find",
        json!({"scope":"personal","query":"PERSONAL-REWRITTEN"}),
    );
    let requests = asks(h, provider, reader, "find my confirmed preference").await?;
    let visible = page(&requests)?;
    let source = &visible["untrusted_data"][0]["source"];
    assert!(source.is_string());
    assert_eq!(visible["untrusted_data"][0]["kind"], "profile");
    ask(
        provider,
        "reopen",
        json!({"scope":"personal","source":source}),
    );
    let again = asks(h, provider, reader, "open the preference").await?;
    assert_eq!(page(&again)?["untrusted_data"][0]["source"], *source);
    let own = h.actor_memory(&h.memory, reader, ActorPhase::Speak).await?;
    let project = own
        .search(SearchRequest::Find {
            query: SearchQuery::new("PERSONAL-REWRITTEN".into()),
        })
        .await?;
    assert!(project.hits.is_empty());
    assert!(
        own.search(SearchRequest::Open {
            source: source.as_str().unwrap().into()
        })
        .await
        .is_err()
    );
    Ok(())
}
