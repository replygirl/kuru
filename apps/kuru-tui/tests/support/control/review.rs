//! The original and relay speak JSON-RPC to the same running evaluator.
use super::*;

const TARGET: &str = "never-created.txt";
const DISPLAY: usize = 64 * 1024;

impl Surface {
    async fn review(&mut self, turn: &Value) -> Result<Value> {
        // A missing offer should diagnose a prompt that already settled.
        loop {
            if let Some(index) = self.events.iter().position(|e| {
                e["params"]["turn"] == *turn
                    && (e["method"] == "control.review" || e["params"]["kind"] == "terminal")
            }) {
                let event = self.events.remove(index);
                ensure!(
                    event["method"] == "control.review",
                    "turn settled before review: {event}"
                );
                return Ok(event["params"].clone());
            }
            let event = self.read().await?;
            self.events.push(event);
        }
    }

    async fn answer(&mut self, id: &Value, decision: &str, accepted: bool) -> Result<()> {
        let response = self
            .call("review.answer", json!({"request":id,"decision":decision}))
            .await?;
        if accepted {
            ensure!(response["result"]["request"] == *id, "{response}");
        } else {
            ensure!(response["error"]["code"] == -32003, "{response}");
        }
        Ok(())
    }
}

#[tokio::test]
async fn control_delegates_a_single_exact_tool_request_and_closes_on_both_clients() -> Result<()> {
    let env = Sandbox::warmed().await;
    timeout(Duration::from_secs(150), async {
        let fixture = rpc::WriteFixture::start(&env, "ask", TARGET).await?;
        let mut owner = Surface::start_with(
            &env,
            "responses",
            &["control", "host", "--review-tools", "grants"],
        )
        .await?;
        let (auth, _) = owner.hello_with(DISPLAY).await?;
        ensure!(auth["review"] == json!({"tools":"grants","instructions":false}));
        let session = auth["session"].as_str().context("session")?;
        let mut attached = Surface::start(&env, &["control", "attach", session]).await?;
        let (access, _) = attached.hello_with(DISPLAY).await?;
        ensure!(
            access["submit"] == false
                && access["review"] == json!({"tools":"disabled","instructions":false})
        );
        let turn = owner.submit("write a file", false).await?;
        let q = owner.review(&turn).await?;
        ensure!(
            q["kind"] == "tool"
                && q["choices"] == json!(["once", "session", "always", "deny"])
                && q.to_string().contains(TARGET),
            "{q}"
        );
        let id = &q["request"];
        let delegated = json!({"request":id,"client":access["client"]});
        attached.answer(id, "once", false).await?;
        let snapshot = attached.call("session.snapshot", json!({})).await?;
        ensure!(
            !snapshot.to_string().contains(TARGET)
                && attached
                    .events
                    .iter()
                    .all(|e| e["method"] != "control.review")
        );
        ensure!(
            owner.call("review.delegate", delegated.clone()).await?["result"]["request"] == *id
        );
        ensure!(owner.call("review.delegate", delegated).await?["error"]["code"] == -32003);
        let mut restricted = q.clone();
        restricted["choices"] = json!(["once", "deny"]);
        ensure!(attached.review(&turn).await? == restricted);
        attached.answer(id, "always", false).await?;
        attached.answer(id, "session", false).await?;
        attached.answer(id, "trust_once", false).await?;
        ensure!(!env.project.join(TARGET).exists());
        attached.answer(id, "once", true).await?;
        owner.answer(id, "deny", false).await?;
        for client in [&mut owner, &mut attached] {
            client
                .expect("control.review_closed", |p| p["request"] == *id)
                .await?;
            let result = client.terminal(&turn).await?;
            ensure!(
                result["status"] == "completed" && result["answer"]["text"] == "Final answer",
                "{result}"
            );
            ensure!(
                client
                    .events
                    .iter()
                    .all(|e| !e.to_string().contains("PRIVATE_FILE_DATA")
                        && !e.to_string().contains("PRIVATE_DELIBERATION"))
            );
        }
        ensure!(std::fs::read_to_string(env.project.join(TARGET))? == "PRIVATE_FILE_DATA");
        attached.detach().await?.finish(Ok(())).await?;
        owner.detach().await?.finish(Ok(())).await?;
        ensure!(!fixture.finish().await);
        Ok(())
    })
    .await
    .context("delegated control review")?
}

#[tokio::test]
async fn control_declared_presence_incomplete_display_and_explicit_deny_never_grant_a_write()
-> Result<()> {
    for (action, bytes, enabled) in [
        ("ask", DISPLAY, false),
        ("ask", 1, true),
        ("deny", DISPLAY, true),
        ("ask", DISPLAY, true),
    ] {
        let env = Sandbox::warmed().await;
        timeout(Duration::from_secs(150), async {
            let fixture = rpc::WriteFixture::start(&env, action, TARGET).await?;
            let mut args = vec!["control", "host"];
            if enabled {
                args.extend(["--review-tools", "once"]);
            }
            let mut owner = Surface::start_with(&env, "responses", &args).await?;
            owner.hello_with(bytes).await?;
            let turn = owner.submit("try a write", false).await?;
            let offer = enabled && action == "ask" && bytes == DISPLAY;
            if offer {
                let q = owner.review(&turn).await?;
                ensure!(q["choices"] == json!(["once", "deny"]));
                let id = &q["request"];
                let invalid = owner
                    .call(
                        "review.answer",
                        json!({"request":id,"decision":"once","scope":"override"}),
                    )
                    .await?;
                ensure!(invalid["error"]["code"] == -32602);
                owner.answer(id, "deny", true).await?;
                owner
                    .expect("control.review_closed", |p| p["request"] == *id)
                    .await?;
            }
            let result = owner.terminal(&turn).await?;
            ensure!(result["status"] == "completed", "{result}");
            ensure!(!env.project.join(TARGET).exists());
            ensure!(owner.events.iter().all(|e| e["method"] != "control.review"));
            owner.detach().await?.finish(Ok(())).await?;
            let required = fixture.finish().await;
            if !offer && action == "ask" {
                ensure!(required, "missing permission-required disposition");
            }
            anyhow::Ok(())
        })
        .await
        .with_context(|| format!("action {action}, display {bytes}, enabled {enabled}"))??;
    }
    Ok(())
}

#[tokio::test]
async fn control_nested_manifest_requires_distinct_trust_and_cannot_be_delegated() -> Result<()> {
    let env = Sandbox::warmed().await;
    timeout(Duration::from_secs(150), async {
        let target = "nested/never-created.txt";
        std::fs::create_dir_all(env.project.join("nested"))?;
        std::fs::write(
            env.project.join("nested/AGENTS.md"),
            "PRIVATE_INSTRUCTION_BODY",
        )?;
        let fixture = rpc::WriteFixture::start(&env, "allow", target).await?;
        let mut owner = Surface::start_with(
            &env,
            "responses",
            &["control", "host", "--review-instructions"],
        )
        .await?;
        let (auth, _) = owner.hello_with(DISPLAY).await?;
        let session = auth["session"].as_str().context("session")?;
        let mut other = Surface::start(&env, &["control", "attach", session]).await?;
        let (client, _) = other.hello_with(DISPLAY).await?;
        let turn = owner.submit("write under nested", false).await?;
        let review = owner.review(&turn).await?;
        let id = &review["request"];
        ensure!(
            review["kind"] == "instructions"
                && review["manifest"].as_str().is_some_and(
                    |v| v.contains("AGENTS.md") && !v.contains("PRIVATE_INSTRUCTION_BODY")
                ),
            "{review}"
        );
        ensure!(
            owner
                .call(
                    "review.delegate",
                    json!({"request":id,"client":client["client"]})
                )
                .await?["error"]["code"]
                == -32003
        );
        other.answer(id, "trust_once", false).await?;
        owner.answer(id, "once", false).await?;
        owner.answer(id, "reject", true).await?;
        owner
            .expect("control.review_closed", |p| p["request"] == *id)
            .await?;
        let result = other.terminal(&turn).await?;
        ensure!(
            result["status"] == "completed" && !env.project.join(target).exists(),
            "{result}"
        );
        ensure!(
            other
                .events
                .iter()
                .all(|e| e["method"] != "control.review" && e["method"] != "control.review_closed")
        );
        other.detach().await?.finish(Ok(())).await?;
        owner.detach().await?.finish(Ok(())).await?;
        fixture.finish().await;
        Ok(())
    })
    .await
    .context("instruction control review")?
}
