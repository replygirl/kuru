//! Exercise a new process with no inference credentials on every read.
use super::{Sandbox, memory};
use anyhow::{Context, Result, ensure};
use kuru_core::{ContentBlock, Message};
use kuru_memory::{MemoryStore, test_support};
use serde_json::{Value, json};

#[tokio::test]
async fn memory_search_reads_typed_words_across_owners_and_reopens_in_another_process() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        ensure!(!env.run(&["memory", "search", "missing"]).status.success());
        let scope = kuru_runtime::project_scope(&env.project)?;
        ensure!(!MemoryStore::exists(&env.data, &scope)?);
        let options = test_support::warmed_open_options(env.data.clone(), scope.clone()).await?;
        let store = MemoryStore::open(options.clone()).await?;
        let path = format!("{scope}/ifs/identity/elm");
        store
            .append_session_message(
                &format!("{path}/notes"),
                "prior",
                &Message::text("note", "compass south"),
            )
            .await?;
        store
            .append_session_message(
                &format!("{scope}/ifs/identity/oak/notes"),
                "next",
                &Message::text("note", "compass north"),
            )
            .await?;
        store
            .checkpoint_session(
                &path,
                "current",
                &[
                    Message::tool_result("compass", json!({"text":"compass tool"}), false),
                    Message {
                        role: "assistant".into(),
                        blocks: vec![ContentBlock::ReasoningSummary {
                            text: "compass thinking".into(),
                        }],
                    },
                ],
                &[],
            )
            .await?;
        store.close().await?;

        let read = |args: &[&str]| -> Result<Value> {
            let output = env
                .command_for("responses")
                .env_remove("OPENAI_API_KEY")
                .args(["memory", "search"])
                .args(args)
                .output()?;
            ensure!(
                output.status.success(),
                "memory search {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            Ok(serde_json::from_slice(&output.stdout)?)
        };
        let page = read(&["--limit", "1", "compass"])?;
        let hit = &page["hits"][0];
        ensure!(
            hit["owner"] == "oak"
                && hit["session"] == "next"
                && hit["kind"] == "note"
                && hit["excerpt"] == "compass north"
        );
        let source = hit["source"].as_str().context("missing search source")?;
        ensure!(read(&["--open", source])?["hits"][0] == *hit);
        let cursor = page["next"].as_str().context("missing search cursor")?;
        let more = read(&["--cursor", cursor, "compass"])?;
        ensure!(more["next"].is_null() && more["hits"][0]["owner"] == "elm");
        let selected = read(&[
            "--owner",
            "elm",
            "--session",
            "prior",
            "--kind",
            "note",
            "--order",
            "oldest",
            "compass",
            "south",
        ])?;
        ensure!(selected["hits"] == more["hits"]);
        let tools = read(&["--tools", "--order", "newest", "compass"])?;
        ensure!(tools["hits"].as_array().unwrap().len() == 3);
        ensure!(tools["hits"][0]["kind"] == "tool" && !tools.to_string().contains("thinking"));
        for invalid in [
            &["memory", "search", "--open", source, "compass"][..],
            &["memory", "search", "--cursor", cursor, "different"],
            &["memory", "search", "--limit", "0", "compass"],
            &["memory", "search", "--kind", "unknown", "compass"],
            &["memory", "search"],
        ] {
            ensure!(!env.run(invalid).status.success());
        }
        memory::await_owner_exit(&options)?;
        Ok(())
    })
    .await
}
