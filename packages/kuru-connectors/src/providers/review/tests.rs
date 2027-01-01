use super::*;
use crate::test_support::{HttpFixture, Reply};
use kuru_core::{NativeTool, ProviderModels};
use serde_json::{Value, json};
use std::time::Duration;

pub(super) fn evidence(args: &Value) -> Evidence<'_> {
    Evidence {
        intent: "Change docs/setup.md to port 9000.",
        guidance: "Only modify docs.",
        tool: NativeTool::FileWrite,
        target: Some("docs/setup.md"),
        arguments: args,
        shell: None,
    }
}

fn model(id: &str, efforts: &[&str]) -> ModelInfo {
    ModelInfo {
        id: id.into(),
        name: id.into(),
        efforts: efforts.iter().map(|v| v.to_string()).collect(),
        default_effort: None,
        metadata: Default::default(),
    }
}

#[test]
fn picks_only_models_and_efforts_the_route_can_serve() -> Result<()> {
    let models = [
        model("gpt-6-luna", &["high", "low", "none", "medium"]),
        model("other", &["future", "high"]),
    ];
    let chosen = select(ProviderRoute::Codex, "other", &models)?;
    assert_eq!(chosen.id, "gpt-6-luna");
    assert_eq!(chosen.fast.as_deref(), Some("none"));
    assert_eq!(chosen.deeper.as_deref(), Some("low"));
    let custom = ProviderRoute::ChatCompletions {
        api_base: "https://test.invalid",
        api_key_env: None,
    };
    let chosen = select(custom, "other", &models)?;
    assert!(chosen.fast.is_none() && chosen.deeper.is_none());
    assert_eq!(chosen.id, "other");
    assert!(select(custom, "auto", &models).is_err());
    assert!(select(ProviderRoute::Demo, "demo", &[]).is_err());
    let anthropic = ProviderRoute::Messages {
        api_base: "https://api.anthropic.com/v1",
        api_key_env: "FAKE",
    };
    let models = [model("claude-haiku-4-5", &["medium", "high", "low"])];
    let chosen = select(anthropic, "other", &models)?;
    assert_eq!(chosen.id, models[0].id);
    assert_eq!(chosen.deeper.as_deref(), Some("medium"));
    let models = [models[0].clone(), model("claude-haiku-5-5", &[])];
    let chosen = select(anthropic, "other", &models)?;
    assert_eq!(chosen.id, "claude-haiku-5-5");
    assert_eq!(chosen.fast.as_deref(), Some("low"));
    assert_eq!(chosen.deeper.as_deref(), Some("medium"));
    let other = ProviderRoute::Messages {
        api_base: "https://test.invalid",
        api_key_env: "FAKE",
    };
    assert_eq!(select(other, "other", &models)?.id, "other");
    assert!(select(other, "claude-haiku-5-5", &models)?.fast.is_none());
    let config = Config {
        provider: "responses".into(),
        ..Default::default()
    };
    let provider = Arc::new(super::super::ResponsesProvider::new(
        &config.api_base,
        "FIXTURE",
    )?);
    let native = for_provider(&config, provider.clone(), &[])?;
    assert_eq!(native.source(), ReviewSource::Provider);
    assert_eq!(native.model(), Some(choices::DECISIONS_MODEL));
    assert!(for_provider(&Config::default(), provider, &models).is_err());
    let config = Config {
        provider: "responses".into(),
        api_base: "https://test.invalid/v1".into(),
        model: "custom".into(),
        ..Default::default()
    };
    let provider = Arc::new(super::super::ResponsesProvider::new(
        &config.api_base,
        "FIXTURE",
    )?);
    assert_eq!(
        for_provider(&config, provider, &models)?.model(),
        Some("custom")
    );
    Ok(())
}

#[test]
fn incomplete_or_tool_responses_cannot_authorize() {
    for (label, expected) in [
        ("ALLOW", Judgment::Allow),
        (" DENY\n", Judgment::Deny),
        ("ASK", Judgment::Ask),
        ("UNCERTAIN", Judgment::Uncertain),
    ] {
        let mut answer = Completion::from_legacy(label, vec![], 2, 1);
        assert_eq!(completed(answer.clone()).unwrap().judgment, expected);
        answer.stop_reason = Some("length".into());
        assert!(completed(answer).is_err());
    }
    let mut answer = Completion::from_legacy("ALLOW", vec![], 2, 1);
    answer
        .blocks
        .push(ContentBlock::Text { text: "ASK".into() });
    assert!(completed(answer).is_err());
    assert!(completed(Completion::from_legacy("ALLOW now", vec![], 2, 1)).is_err());
    let mut one = SingleAttempt(false);
    assert!(one.isolated());
    one.attempt_started().unwrap();
    assert!(one.send_limit_reached() && one.attempt_started().is_err());
}

#[tokio::test]
async fn compatible_chat_is_stateless_and_cannot_retry_a_failed_review() -> Result<()> {
    let event = json!({"id":"test","choices":[{"index":0,"delta":{"role":"assistant","content":"UNCERTAIN"},"finish_reason":"stop"}]});
    let mut reply = Reply::sse(json!({}));
    reply.body = format!("data: {event}\n\ndata: [DONE]\n\n");
    let mut failure = Reply::json(json!({"error":{"message":"PRIVATE"}}));
    failure.status = axum::http::StatusCode::TOO_MANY_REQUESTS;
    let peer = HttpFixture::new(vec![reply, failure]).await;
    let provider = Arc::new(super::super::chat::ChatProvider::new(
        &peer.url,
        None,
        ProviderModels::default(),
        Arc::default(),
    )?);
    let config: Config = serde_json::from_value(
        json!({"provider":"chat","model":"fixed","providers":{"chat":{"protocol":"chat-completions","api_base":peer.url}}}),
    )?;
    let reviewer = for_provider(&config, provider, &[model("fixed", &["minimal", "medium"])])?;
    assert!(reviewer.supports_deeper());
    let args = json!({"path":"docs/setup.md","content":"9000"});
    let input = evidence(&args);
    let first = tokio::time::timeout(
        Duration::from_secs(7),
        reviewer.assess(&input, ReviewPass::Fast),
    )
    .await??;
    assert_eq!(first.judgment, Judgment::Uncertain);
    let error = tokio::time::timeout(
        Duration::from_secs(7),
        reviewer.assess(&input, ReviewPass::Deeper),
    )
    .await?
    .unwrap_err();
    assert!(!error.to_string().contains("PRIVATE"));
    let requests = peer.requests.lock().await;
    assert_eq!(requests.len(), 2);
    for (r, effort) in requests.iter().zip(["minimal", "medium"]) {
        assert_eq!(r.uri.path(), "/chat/completions");
        assert_eq!(r.body["model"], "fixed");
        assert_eq!(r.body["reasoning_effort"], effort);
        assert!(r.body["max_tokens"].as_u64().unwrap() <= 256);
        assert!(r.body.get("tools").is_none_or(|v| v == &json!([])));
        let messages = r.body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[1]["content"], serde_json::to_string(&input)?);
    }
    Ok(())
}
