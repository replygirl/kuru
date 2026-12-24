//! Session selection never transports observers, queued work or old cursors.
use super::*;

impl Surface {
    async fn manage(&mut self, method: &str, params: Value) -> Result<Value> {
        let reply = self.call(method, params).await?;
        ensure!(reply["result"].is_object(), "{method}: {reply}");
        Ok(reply["result"].clone())
    }
    async fn row(&mut self, id: &Value) -> Result<Value> {
        let page = self.manage("session.list", json!({})).await?;
        ensure!(
            page["next"].is_null()
                && page["total"].as_u64()
                    == page["sessions"].as_array().map(|rows| rows.len() as u64),
            "{page}"
        );
        let row = page["sessions"]
            .as_array()
            .context("catalog page")?
            .iter()
            .find(|row| row["session"] == *id)
            .context("catalog entry")?;
        ensure!(row.get("workspace_origin").is_none() && row.get("live_driver").is_none());
        Ok(row.clone())
    }
}

#[tokio::test]
async fn control_catalog_rotates_private_attachments_and_preserves_the_saved_prefix() -> Result<()>
{
    let env = Sandbox::warmed().await;
    timeout(Duration::from_secs(180), async {
        let mut owner = Surface::start(&env, &["control", "host"]).await?;
        let (first, base) = owner.hello().await?;
        let id = &first["session"];
        let first_id = id.as_str().context("session")?;
        let turn = owner.submit("only for the first session", false).await?;
        let result = owner.terminal(&turn).await?;
        ensure!(result["status"] == "completed", "{result}");
        let node = owner.row(id).await?["head"].clone();
        ensure!(node.is_string());
        let bad = owner
            .call(
                "session.rename",
                json!({"session":id,"label":"invalid","force":true}),
            )
            .await?;
        ensure!(bad["error"]["code"] == -32602);
        owner
            .manage("session.rename", json!({"session":id,"label":"Original"}))
            .await?;
        ensure!(owner.row(id).await?["label"] == "Original");
        for (method, params) in [
            ("session.remove", json!({"session":id})),
            ("session.resume", json!({"session":"missing"})),
            ("session.fork", json!({"session":id,"node":"missing"})),
        ] {
            let reply = owner.call(method, params).await?;
            ensure!(reply["error"]["code"] == -32004, "{reply}");
            ensure!(owner.manage("session.snapshot", json!({})).await?["session"] == *id);
        }
        let next = owner.manage("session.create", json!({})).await?;
        ensure!(
            next["session"] != *id
                && next["client"] != first["client"]
                && next["snapshot"]["generation"] != base["generation"]
                && next["snapshot"]["answer"].is_null()
                && next["snapshot"]["seq"] == 0
                && next["snapshot"]["queue"] == json!([]),
            "{next}"
        );
        ensure!(!env.run(&["control", "attach", first_id]).status.success());
        let mut observer = Surface::start(
            &env,
            &[
                "control",
                "attach",
                next["session"].as_str().context("new id")?,
            ],
        )
        .await?;
        let (_, view) = observer.hello().await?;
        ensure!(view == next["snapshot"], "{view}");
        observer.detach().await?.finish(Ok(())).await?;
        owner
            .manage("session.remove", json!({"session":id}))
            .await?;
        ensure!(owner.row(id).await?["state"] == "removed");
        ensure!(
            owner.call("session.resume", json!({"session":id})).await?["error"]["code"] == -32004
        );
        owner
            .manage("session.restore", json!({"session":id}))
            .await?;
        let restored = owner
            .manage("session.resume", json!({"session":id}))
            .await?;
        ensure!(
            restored["session"] == *id
                && restored["snapshot"]["answer"] == result["answer"]
                && restored["snapshot"]["generation"] != base["generation"],
            "{restored}"
        );
        let fork = owner
            .manage(
                "session.fork",
                json!({"session":id,"node":node,"label":"From the answer"}),
            )
            .await?;
        ensure!(
            fork["session"] != *id && fork["snapshot"]["answer"] == result["answer"],
            "{fork}"
        );
        ensure!(owner.row(&fork["session"]).await?["label"] == "From the answer");
        ensure!(owner.manage("session.close", json!({})).await?["closed"] == true);
        owner.worker.finish(Ok(())).await?;
        let mut reopened = Surface::start(&env, &["control", "host", "--resume", first_id]).await?;
        let (_, last) = reopened.hello().await?;
        ensure!(last["answer"] == result["answer"]);
        reopened.detach().await?.finish(Ok(())).await?;
        Ok(())
    })
    .await
    .context("session lifecycle")?
}

#[tokio::test]
async fn control_drive_grants_exclude_the_catalog_and_switching_waits_for_exclusive_idle()
-> Result<()> {
    let env = Sandbox::warmed().await;
    timeout(Duration::from_secs(150), async {
        let hook = blocked(&env).await?;
        let mut owner = Surface::start(&env, &["control", "host"]).await?;
        let (first, base) = owner.hello().await?;
        let session = first["session"].as_str().context("active session")?;
        let (mut writer, _) = owner.writer(&env, session).await?;
        for method in [
            "session.list",
            "session.create",
            "session.rename",
            "session.remove",
            "session.restore",
            "session.resume",
            "session.fork",
            "session.close",
        ] {
            let reply = writer.call(method, json!({})).await?;
            ensure!(
                reply["error"]["code"] == -32003 && reply.get("result").is_none(),
                "{method}: {reply}"
            );
        }
        ensure!(owner.call("session.close", json!({})).await?["error"]["code"] == -32003);
        ensure!(owner.call("session.create", json!({})).await?["error"]["code"] == -32004);
        owner.manage("session.list", json!({})).await?;
        let turn = writer
            .submit("accepted through delegated access", false)
            .await?;
        let mut barrier = reached(&hook).await?;
        writer.detach().await?.finish(Ok(())).await?;
        for method in ["session.create", "session.list"] {
            let rejected = owner.call(method, json!({})).await?;
            ensure!(rejected["error"]["code"] == -32004, "{rejected}");
        }
        ensure!(owner.call("session.close", json!({})).await?["error"]["code"] == -32003);
        barrier.write_all(b"ok\n").await?;
        ensure!(owner.terminal(&turn).await?["status"] == "completed");
        let current = owner.manage("session.snapshot", json!({})).await?;
        ensure!(current["session"] == session && current["generation"] == base["generation"]);
        ensure!(owner.manage("session.close", json!({})).await?["closed"] == true);
        owner.worker.finish(Ok(())).await?;
        Ok(())
    })
    .await
    .context("busy session operation")?
}
