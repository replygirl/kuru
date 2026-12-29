#![cfg(test)]

use std::sync::Arc;

use kuru::ui::{View, draw, project_initial_view, project_runtime_snapshot};
use kuru_connectors::{DemoProvider, Provider, ProviderEvent, ProviderSink};
use kuru_core::{
    Completion, CompletionRequest, Config, Mode, ModeProfile, ModelInfo, Relationship,
    RelationshipKind, ToolCall,
};
use kuru_memory::MemoryStore;
use kuru_runtime::{Event, Harness, PeerMessage};
use ratatui::{Terminal, backend::TestBackend};

/// An alliance speaks only when each member offers the same words in its own
/// draft. Everything else keeps the demo replies.
struct Allies(Vec<String>);

#[async_trait::async_trait]
impl Provider for Allies {
    async fn models(&self) -> anyhow::Result<Vec<ModelInfo>> {
        DemoProvider.models().await
    }

    async fn stream(
        &self,
        request: CompletionRequest,
        sink: &mut dyn ProviderSink,
    ) -> anyhow::Result<()> {
        if !request.tools.iter().any(|tool| tool.name == "joint_bid") {
            return DemoProvider.stream(request, sink).await;
        }
        let alliance = Relationship::new(RelationshipKind::Alliance, self.0.clone())?;
        let bid = ToolCall {
            id: "bid".into(),
            name: "joint_bid".into(),
            arguments: serde_json::json!({
                "relationship": alliance.id,
                "statement": "Keep one shared design",
                "level": 0.9
            }),
        };
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            "Offering a shared reply",
            vec![bid],
            7,
            3,
        )))
        .await
    }
}

async fn fixture() -> (tempfile::TempDir, Harness) {
    let project = tempfile::tempdir().unwrap();
    let members = ModeProfile::builtin(Mode::Freudian)
        .roles
        .authored_order()
        .into_iter()
        .take(2)
        .collect();
    let harness = Harness::new(
        Config {
            provider: "demo".into(),
            model: "demo".into(),
            mode: Mode::Freudian,
            max_rounds: 1,
            dream_every: 0,
            dream_on_exit: false,
            ..Config::default()
        },
        project.path(),
        MemoryStore::temporary().await.unwrap(),
        Arc::new(Allies(members)),
        None,
    )
    .await
    .unwrap();
    (project, harness)
}

fn screen(view: &View) -> String {
    let mut terminal = Terminal::new(TestBackend::new(144, 45)).unwrap();
    terminal.draw(|frame| draw(frame, view)).unwrap();
    terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|cell| cell.symbol())
        .collect()
}

#[tokio::test]
async fn runtime_adapter_projects_real_relationship_completion_and_sanitized_route() {
    kuru_memory::test_support::closing(async {
        let (project, mut harness) = fixture().await;
        let seeded = harness.run("history seed").await.unwrap();
        let members = harness.topology.parts[..2]
            .iter()
            .map(|part| part.id.clone())
            .collect::<Vec<_>>();
        let relation = harness
            .relate(RelationshipKind::Alliance, members.clone())
            .await
            .unwrap();
        let initial = project_initial_view(&harness).await.unwrap();
        // The restored history names the seeded speaker as the live view does.
        let seeded_name = initial
            .runtime
            .parts
            .iter()
            .find(|(id, _)| *id == seeded.speaker)
            .map(|(_, name)| name.split(" · ").next().unwrap().to_owned())
            .expect("seeded speaker is in the roster");
        assert_ne!(seeded_name, seeded.speaker);
        assert_eq!(
            initial.transcript,
            vec![
                ("user".into(), "history seed".into()),
                (seeded_name, seeded.text),
            ]
        );
        assert_eq!(initial.session, harness.session.id);
        assert_eq!(
            initial.project,
            project.path().file_name().unwrap().to_string_lossy()
        );
        assert_eq!(initial.runtime.turns, harness.session.turns);
        assert_eq!(initial.runtime.mode, "freudian");
        assert_eq!(initial.runtime.model, "demo");
        assert_eq!(initial.runtime.effort, "default");
        assert_eq!(
            initial.runtime.parts,
            harness
                .topology
                .parts
                .iter()
                .filter(|part| part.active)
                .map(|part| (part.id.clone(), format!("{} · {}", part.name, part.role)))
                .collect::<Vec<_>>()
        );
        let snapshot = project_runtime_snapshot(&harness);
        assert_eq!(snapshot.turns, harness.session.turns);
        assert_eq!(snapshot.mode, harness.config.mode.to_string());
        assert_eq!(snapshot.model, harness.config.model);
        assert_eq!(snapshot.effort, "default");
        assert_eq!(snapshot.relationships, vec![relation.clone()]);
        assert_eq!(snapshot.focus.as_deref(), Some(relation.id.as_str()));

        let mut view = View::from_initial(project_initial_view(&harness).await.unwrap(), vec![]);
        view.motion = false;
        view.transcript
            .push(("user".into(), "Shared design".into()));
        let output = harness.run("Shared design").await.unwrap();
        assert_eq!(output.speaker, relation.id);
        let returned_text = output.text.clone();
        let returned_tokens = (output.input_tokens, output.output_tokens);
        for event in output.events.clone() {
            view.event(event);
        }
        view.complete_turn(output);
        view.apply_runtime(project_runtime_snapshot(&harness));

        let route = PeerMessage::new(
            &members[0],
            &members[1],
            &harness.session.id,
            "PRIVATE_PEER_TEXT_MUST_STAY_INTERNAL",
        )
        .unwrap();
        view.event(Event::Peer {
            actor: members[0].clone(),
            envelope: route.rpc(),
        });
        let rendered = screen(&view);
        for expected in [
            "Shared design",
            "alliance",
            "Relationships",
            "Peer exchange",
        ] {
            assert!(
                rendered.contains(expected),
                "missing {expected}:\n{rendered}"
            );
        }
        assert!(rendered.contains(&format!(
            "{} → {}",
            harness.topology.parts[0].name, harness.topology.parts[1].name
        )));
        assert!(!rendered.contains("PRIVATE_PEER_TEXT_MUST_STAY_INTERNAL"));
        assert!(
            rendered.contains(&format!(
                "{} in   {} out",
                returned_tokens.0, returned_tokens.1
            )),
            "{rendered}"
        );
        assert_eq!(view.speaker_id, relation.id);
        assert_eq!(view.transcript.last().unwrap().1, returned_text);
        assert_eq!(view.turns, harness.session.turns);
        assert_eq!(view.mode, harness.config.mode.to_string());
        assert_eq!(view.model, harness.config.model);
        assert_eq!(view.effort, "default");
        assert_eq!(view.parts, project_runtime_snapshot(&harness).parts);
    })
    .await
}
