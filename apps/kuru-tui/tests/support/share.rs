//! One real checked memory, plus fresh CLI processes without provider access.
use super::Sandbox;

use anyhow::{Context, Result, ensure};
use kuru_core::{Message, Mode, ModeProfile, Relationship, RelationshipKind};
use kuru_memory::{
    MemoryStore, PublicTurnFormat, PublicTurnKind, PublicTurnRecord, PublicTurnSettlement,
    ReasoningSummaryRecord, SESSION_CATALOG_RECORD_FORMAT, SessionCatalogRecord,
    SessionLifecycleState, public_turn_node_id,
};
use serde_json::json;

const SESSION: &str = "00000000-0000-4000-8000-000000000042";
const OUTPUT: &str = "reader's copy.html";

async fn record_episode(
    memory: &MemoryStore,
    profile: &ModeProfile,
    scope: &str,
    actor: &str,
) -> Result<i64> {
    use kuru_core::{ActorPhase, visibility::Request};
    use kuru_memory::{WriteProvenance, Writer};

    let mut writes =
        WriteProvenance::runtime(kuru_runtime::mode_version(profile), Some(SESSION.into()));
    writes.project = Some(scope.into());
    writes.turn_id = Some("evening".into());
    let location = profile.locations(scope, actor)?;
    memory
        .with_provenance(writes.clone())
        .append_session_message(
            &location.history,
            SESSION,
            &Message::text("user", "PRIVATE episode source"),
        )
        .await?;
    writes.turn_id = None;
    let candidate = memory.begin_candidate("dream").await?;
    let view = candidate.view().with_provenance(writes);
    let grant = profile.grant(Request {
        scope,
        session: SESSION,
        actor,
        phase: ActorPhase::Dream,
        completed_turns: 4,
        view: candidate.branch(),
    })?;
    let owner = view.for_actor(grant.into())?.authored(&Writer::Part {
        id: actor.into(),
        member: None,
        instruction_sha256: "a".repeat(64),
    })?;
    owner
        .record_reflection("PRIVATE-dream", "Chosen observation")
        .await?
        .context("missing episode")?;
    let notes = view.notes(&location.notes, 1).await?;
    let row = notes.first().context("missing note")?;
    ensure!(
        row.derived.is_some(),
        "fixture requires an attributable episode"
    );
    candidate.promote().await?;
    Ok(row.sequence)
}

async fn seed(options: kuru_memory::OpenOptions, scope: &str) -> Result<(String, String, String)> {
    let profile = ModeProfile::builtin(Mode::Ifs);
    let parts = profile.roles.seeds();
    let id = &parts[0].id;
    let mut turns = vec![];
    let mut predecessor = None;
    for (turn, time, question, reply) in [
        ("old", None, "Undated question", "Early response"),
        (
            "day",
            Some(86_400_123),
            "Please read <script>bad()</script> & more.",
            "Leave out this answer",
        ),
        (
            "evening",
            Some(172_799_999),
            "Second question",
            "Response before midnight",
        ),
        (
            "later",
            Some(172_800_000),
            "Unselected day",
            "Next midnight",
        ),
    ] {
        let node_id = public_turn_node_id(SESSION, turn)?;
        turns.push(PublicTurnRecord {
            node_id: node_id.clone(),
            origin_session_id: SESSION.into(),
            turn_id: turn.into(),
            kind: PublicTurnKind::Primary,
            continuation_of_node_id: None,
            predecessor_node_id: predecessor,
            settlement: PublicTurnSettlement::Completed,
            user_entry: Some(Message::text("user", question)),
            channel_source: (turn == "evening").then(|| {
                Box::new(kuru_memory::ChannelSource {
                    channel: "telegram".into(),
                    conversation: "PRIVATE-room".into(),
                    scheduled: false,
                })
            }),
            speaker_id: Some(if turn == "evening" {
                id.clone()
            } else {
                "Laurel".into()
            }),
            added_inputs: None,
            terminal_entries: vec![Message::text("assistant", reply)],
            admitted_at_unix_ms: time,
            record_format: if time.is_some() {
                PublicTurnFormat::Dated
            } else {
                PublicTurnFormat::Original
            },
        });
        predecessor = Some(node_id);
    }
    let catalog = SessionCatalogRecord {
        session_id: SESSION.into(),
        mode: Mode::Ifs,
        label: "PRIVATE automatic title".into(),
        created_order: 1,
        updated_order: 1,
        lifecycle_generation: 0,
        lifecycle_state: SessionLifecycleState::Active,
        head_node_id: predecessor,
        pending_node_id: None,
        legacy_prefix: None,
        fork_provenance: None,
        workspace_origin: None,
        record_format: SESSION_CATALOG_RECORD_FORMAT.into(),
    };
    kuru_memory::test_support::seed_public_session(options.clone(), &catalog, &turns).await?;
    let memory = MemoryStore::open(options).await?;
    let link = Relationship::new(
        RelationshipKind::Alliance,
        vec![id.clone(), parts[1].id.clone()],
    )?;
    let keys = profile.memory.state_keys(scope, profile.mode);
    memory
        .put(
            &keys.membership,
            &json!({"record_format":"membership.v1","parts":parts,"relationships":[link]}),
        )
        .await?;
    memory
        .put(
            &keys.state_report(id),
            &json!({"rationale":"PRIVATE state report"}),
        )
        .await?;
    let part = profile.locations(scope, id)?;
    let relation = profile.locations(scope, &link.id)?;
    memory
        .append(&part.history, "assistant", "PRIVATE history")
        .await?;
    memory
        .append(&relation.history, "assistant", "PRIVATE deliberation")
        .await?;
    memory
        .put_reasoning_summaries(&[ReasoningSummaryRecord {
            session_id: SESSION.into(),
            turn_id: Some("day".into()),
            operation_id: None,
            actor_id: id.clone(),
            invocation_id: "private-step".into(),
            item_id: None,
            output_index: Some(0),
            summary_index: 0,
            text: "PRIVATE reasoning".into(),
        }])
        .await?;
    memory
        .append(&part.notes, "note", "PRIVATE unselected note")
        .await?;
    let sequence = Box::pin(record_episode(&memory, &profile, scope, id)).await?;
    let author = format!("{id}:{sequence}");
    memory
        .append(&relation.notes, "dream", "A relationship's words")
        .await?;
    let edge = format!(
        "{}:{}",
        link.id,
        memory.notes(&relation.notes, 1).await?[0].sequence
    );
    let digest = super::digest::seed(&memory, scope, SESSION).await?;
    let excluded = format!("{}:{}", digest.0, digest.1);
    let candidate = memory.begin_candidate("share test").await?;
    candidate
        .view()
        .append(&part.notes, "dream", "PRIVATE not promoted")
        .await?;
    drop(candidate);
    memory.close().await?;
    Ok((author, edge, excluded))
}

fn confirmation(preview: &str) -> Result<&str> {
    let digest = preview
        .rsplit_once("--confirm ")
        .context("missing confirmation")?
        .1
        .trim();
    ensure!(digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()));
    Ok(digest)
}

#[tokio::test]
async fn local_review_only_shares_selected_text_and_refuses_changes() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let scope = kuru_runtime::project_scope(&env.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone()).await?;
        let (part, relation, digest) = Box::pin(seed(options.clone(), &scope)).await?;
        let output = env.project.join(OUTPUT);
        let run = |args: &[&str]| {
            env.command_for("responses")
                .env_remove("OPENAI_API_KEY")
                .args(["sessions", "share", SESSION, "--output", OUTPUT])
                .args(args)
                .output()
        };
        let preview = |args: &[&str]| -> Result<String> {
            let result = run(args)?;
            ensure!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            Ok(String::from_utf8(result.stdout)?)
        };
        let before = env.success(&["sessions", "export", SESSION, "--format", "jsonl"]);
        let manifest: serde_json::Value = serde_json::from_str(before.lines().next().unwrap())?;
        let revision = manifest["revision"].as_str().unwrap();
        let all = preview(&[])?;
        ensure!(all.contains("Undated question") && all.contains("Next midnight"));
        let name = ModeProfile::builtin(Mode::Ifs).roles.seeds()[0]
            .name
            .clone();
        let speaker = format!("Kuru · {name} · 1");
        let note = format!("Written by Kuru part {name} · 1");
        ensure!(all.contains("Kuru · Laurel") && all.contains(&speaker));
        ensure!(!all.contains("PRIVATE") && !all.contains("Chosen observation"));
        let omitted = format!("{}.2", public_turn_node_id(SESSION, "day")?);
        ensure!(all.contains(&omitted) && all.contains("Leave out this answer"));
        let mut args = vec![
            "--from",
            "1970-01-02",
            "--through",
            "1970-01-02",
            "--note",
            &part,
            "--note",
            &relation,
            "--omit",
            &omitted,
        ];
        let selected = preview(&args)?;
        ensure!(
            selected.contains("<script>bad()</script> & more.") && selected.contains("kuru -C ")
        );
        ensure!(!output.exists());
        for bad in [
            ["--confirm", confirmation(&selected)?],
            ["--omit", "absent.1"],
            ["--note", &digest],
            ["--note", "unrelated:1"],
            ["--from", "2026-02-29"],
        ] {
            let result = run(&bad)?;
            ensure!(
                !result.status.success() && result.stdout.is_empty(),
                "{bad:?}"
            );
            ensure!(!String::from_utf8_lossy(&result.stderr).contains("first digest"));
            ensure!(!output.exists());
        }
        args.extend(["--confirm", confirmation(&selected)?]);
        ensure!(preview(&args)?.is_empty());
        let file = std::fs::read_to_string(&output)?;
        for words in [
            "Person via telegram",
            "Response before midnight",
            "Second question",
            &speaker,
            "Chosen observation",
            "A relationship's words",
            "Written by Kuru relationship alliance · 2",
            &note,
            revision,
            "1970-01-02",
            "00:00:00.123",
            "23:59:59.999",
            "No text or note was shortened",
        ] {
            ensure!(
                file.contains(words) && selected.contains(words),
                "missing {words}"
            );
        }
        for marker in [
            "PRIVATE",
            "Leave out this answer",
            "Undated question",
            "Unselected day",
            "Next midnight",
            "first digest",
            "first source",
            "later digest",
            "record_format",
            "terminal_entries",
        ] {
            ensure!(
                !file.contains(marker) && !selected.contains(marker),
                "unexpected {marker}"
            );
        }
        ensure!(file.contains("&lt;script&gt;bad()&lt;/script&gt; &amp; more."));
        for active in ["<script", "<img", "href=", "src=", "http:", "https:"] {
            ensure!(!file.contains(active));
        }
        ensure!(file.contains("default-src 'none'") && file.contains("@media print"));
        ensure!(before == env.success(&["sessions", "export", SESSION, "--format", "jsonl"]));
        std::fs::write(&output, "other file")?;
        ensure!(!run(&args)?.status.success());
        ensure!(std::fs::read_to_string(&output)? == "other file");
        let stale = env.success(&["sessions", "share", SESSION, "--output", "stale.html"]);
        env.success(&["sessions", "rename", SESSION, "New title"]);
        let stale = env.run(&[
            "sessions",
            "share",
            SESSION,
            "--output",
            "stale.html",
            "--confirm",
            confirmation(&stale)?,
        ]);
        ensure!(!stale.status.success() && !env.project.join("stale.html").exists());
        ensure!(String::from_utf8_lossy(&stale.stderr).contains("Preview it again"));
        let help = env.success(&["sessions", "share", "--help"]);
        for flag in [
            "--output",
            "--note",
            "--from",
            "--through",
            "--omit",
            "--confirm",
        ] {
            ensure!(help.contains(flag));
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn selected_note_obeys_the_sessions_reviewed_mode_but_owner_inspection_is_unchanged()
-> Result<()> {
    kuru_memory::test_support::closing(async {
        let env = Sandbox::warmed().await;
        let modes = env.project.join(".kuru/modes");
        std::fs::create_dir_all(&modes)?;
        let file = modes.join("workshop.toml");
        let source = format!(
            "{}\n{}",
            include_str!("../../../kuru-docs/public/workshop.toml"),
            r#""visibility.withhold" = { value = [
  { id = "hold-maker", actor = "workshop.maker", source = { kind = "notes" } }
] }"#
        );
        std::fs::write(&file, &source)?;
        env.success(&["trust", "approve", "--yes"]);
        let result = env.success(&["--mode", "@workshop", "run", "A public turn", "--json"]);
        let first: serde_json::Value = serde_json::from_str(&result)?;
        let session = first["session"].as_str().unwrap();

        let scope = kuru_runtime::project_scope(&env.project)?;
        let options =
            kuru_memory::test_support::warmed_open_options(env.data.clone(), scope.clone()).await?;
        kuru_memory::test_support::await_owner_release(&options).await?;
        let store = MemoryStore::open(options).await?;
        let mut selectors = Vec::new();
        for (actor, text) in [
            ("workshop.maker", "PRIVATE withheld source"),
            ("workshop.reader", "Open note"),
        ] {
            let ns = format!("{scope}/@workshop/identity/{actor}/notes");
            store.append(&ns, "note", text).await?;
            selectors.push(format!(
                "{actor}:{}",
                store.notes(&ns, 1).await?[0].sequence
            ));
        }
        store.close().await?;
        let owner = env.success(&["--mode", "@workshop", "memory", "notes", "workshop.maker"]);
        ensure!(owner.contains("PRIVATE withheld source"));
        let share = ["sessions", "share", session, "--output", OUTPUT];
        let include = [share.as_slice(), &["--note", &selectors[1]]].concat();
        let preview = env.success(&include);
        ensure!(preview.contains("Open note") && !preview.contains("PRIVATE"));
        let denied = env.run(&[include.as_slice(), &["--note", &selectors[0]]].concat());
        ensure!(!denied.status.success() && denied.stdout.is_empty());
        ensure!(!String::from_utf8_lossy(&denied.stderr).contains("PRIVATE"));
        std::fs::write(&file, source.replace("Maker", "Changed maker"))?;
        ensure!(env.success(&share).contains("A public turn"));
        let pending = env.run(&include);
        ensure!(!pending.status.success() && pending.stdout.is_empty());
        ensure!(String::from_utf8_lossy(&pending.stderr).contains("trust"));
        ensure!(!env.project.join(OUTPUT).exists());
        Ok(())
    })
    .await
}
