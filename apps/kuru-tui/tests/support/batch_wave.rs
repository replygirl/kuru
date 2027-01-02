//! The native PTY launches this ignored test in a child. Both platforms drive
//! the production terminal loop, runtime and checked tools.

use std::sync::Arc;

use anyhow::{Result, ensure};
use async_trait::async_trait;
use kuru_connectors::{Provider, ProviderEvent, ProviderSink, ToolHost};
use kuru_core::{
    Completion, CompletionRequest, Config, ContentBlock, Mode, ModelInfo, NativeTool,
    PermissionAction, PermissionRule, PermissionSelector, ToolCall,
};
use kuru_memory::MemoryStore;
use kuru_runtime::Harness;
use serde_json::json;

pub const CHILD: &[&str] = &[
    "--exact",
    "batch_wave::wave_fixture",
    "--ignored",
    "--nocapture",
    "--test-threads=1",
];

struct WaveProvider(u16);

#[async_trait]
impl Provider for WaveProvider {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        let output = if !request.instructions.contains("Phase: speak") {
            Completion::from_legacy("ready", vec![], 0, 0)
        } else if request
            .messages
            .iter()
            .any(|message| message.role == "tool")
        {
            let results: Vec<_> = request
                .messages
                .iter()
                .filter(|message| message.role == "tool")
                .flat_map(|message| &message.blocks)
                .collect();
            ensure!(matches!(results.as_slice(), [
                ContentBlock::ToolResult { call_id, is_error: true, output },
                ContentBlock::ToolResult { call_id: other, is_error: false, .. }
            ] if call_id == "held" && other == "file" && output.as_str().is_some_and(|value| value.contains("cancelled"))));
            Completion::from_legacy("WAVE_CONTINUED", vec![], 0, 0)
        } else {
            Completion::from_legacy(
                "",
                vec![
                    ToolCall {
                        id: "held".into(),
                        name: "web_fetch".into(),
                        arguments: json!({"url":format!("http://wave.fixture:{}/held", self.0)}),
                    },
                    ToolCall {
                        id: "file".into(),
                        name: "file_read".into(),
                        arguments: json!({"path":"sample.txt"}),
                    },
                ],
                0,
                0,
            )
        };
        sink.emit(ProviderEvent::Completed(output)).await
    }
}

#[tokio::test]
#[ignore = "launched inside a native PTY"]
async fn wave_fixture() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let project = tempfile::tempdir()?;
        std::fs::write(project.path().join("sample.txt"), "ready")?;
        // Only this test host can resolve wave.fixture to loopback. Hold the
        // response until the terminal stops the read or the entire turn.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let config = Config {
            mode: Mode::Freudian,
            provider: "demo".into(),
            model: "demo".into(),
            max_parallel: 2,
            dream_every: 0,
            dream_on_exit: false,
            permissions: vec![PermissionRule {
                action: PermissionAction::Allow,
                selector: PermissionSelector::native(NativeTool::WebFetch),
                path: None,
            }],
            ..Config::default()
        };
        let host = ToolHost::new(project.path(), &config)?
            .with_web_fetch_test_route("wave.fixture", address);
        let memory = MemoryStore::temporary().await?;
        let harness = Harness::with_tool_host(
            config,
            project.path(),
            memory.clone(),
            Arc::new(WaveProvider(address.port())),
            None,
            host,
        )
        .await?;
        let result = kuru::ui::run(harness, vec![]).await;
        memory.close().await?;
        result
    })
    .await
}

pub fn check(frame: &vt100::Screen, continued: bool) -> Result<()> {
    // The Windows console can autowrap the entire frame into one logical
    // line. Check neighboring physical rows to keep each state on its call.
    let screen = frame
        .rows(0, frame.size().1.get())
        .collect::<Vec<_>>()
        .join("\n");
    // Inline cards keep the state on the title row. In the rail the
    // immediately following row identifies the same call by its ordinal.
    let has_state = |tool: &str, number: usize, state: &str| {
        let metadata = format!("#{number} · Desire · {state}");
        screen
            .lines()
            .zip(screen.lines().skip(1))
            .any(|(row, next)| {
                row.contains(tool) && (row.contains(state) || next.contains(&metadata))
            })
    };
    ensure!(
        has_state("file_read", 2, "Complete"),
        "completed read lost its result: {screen}"
    );
    ensure!(
        has_state("web_fetch", 1, "Cancelled"),
        "the stopped read lost its cancellation: {screen}"
    );
    ensure!(
        screen.contains("WAVE_CONTINUED") == continued,
        "unexpected continuation: {screen}"
    );
    Ok(())
}

#[test]
fn wrapped_console_rows_keep_the_result_with_its_own_call() {
    let screen = |first: &str, second: &str| {
        let mut parser =
            vt100::Parser::new(5_u16.try_into().unwrap(), 40_u16.try_into().unwrap(), 0);
        let read = format!("file_read #2 · Desire · {first}");
        let fetch = format!("#1 · Desire · {second}");
        parser.process(format!("{read:40}{:40}{fetch:40}WAVE_CONTINUED", "web_fetch").as_bytes());
        assert!(parser.screen().row_wrapped(0));
        parser
    };
    assert!(check(screen("Complete", "Cancelled").screen(), true).is_ok());
    assert!(check(screen("Cancelled", "Complete").screen(), true).is_err());
}
