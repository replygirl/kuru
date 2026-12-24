//! One real terminal loop on both native drivers. Test programs and provider
//! live only in this integration-test process, never in the shipped catalog.
#[cfg(windows)]
use super::SERIAL;
use super::{Sandbox, Terminal, finish, frame};
use anyhow::{Context, Result, ensure};
use kuru_connectors::{Provider, ProviderEvent, ProviderSink, TextDeltaSource};
use kuru_core::{
    Completion, CompletionRequest, Config, ConfigSnapshot, InvocationOverrides, Mode, ModelInfo,
    declaration::{ModeDeclaration, Statement},
};
use kuru_memory::{MemoryStore, test_support};
use serde_json::json;
use std::{path::PathBuf, sync::Arc};

struct Pending;

#[async_trait::async_trait]
impl Provider for Pending {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        ensure!(request.instructions.contains("BRIEF-REGISTER"));
        ensure!(request.instructions.contains("PRIVATE-STEP"));
        ensure!(request.instructions.contains("FRAME-CUE"));
        ensure!(!request.instructions.contains("hidden-alternative"));
        if request.instructions.contains("Phase: speak and act") {
            sink.emit(ProviderEvent::TextDelta {
                item_id: "controlled".into(),
                output_index: 0,
                content_index: 0,
                source: TextDeltaSource::OutputText,
                text: "EXERCISE_WAITING".into(),
            })
            .await?;
            return std::future::pending().await;
        }
        sink.emit(ProviderEvent::Completed(Completion::from_legacy(
            "draft",
            vec![],
            2,
            1,
        )))
        .await
    }
}

#[test]
#[ignore = "dedicated child driven by the native terminal test"]
fn exercise_terminal_child() -> Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(test_support::closing(async {
            let project = PathBuf::from(
                std::env::var_os("KURU_TEST_EXERCISE_PROJECT")
                    .context("missing fixture project")?,
            );
            let data = PathBuf::from(
                std::env::var_os("KURU_TEST_EXERCISE_DATA").context("missing fixture data")?,
            );
            let memory = MemoryStore::open(
                test_support::warmed_open_options(data, kuru_runtime::project_scope(&project)?)
                    .await?,
            )
            .await?;
            let mode = Mode::Freudian;
            let mut declaration = ModeDeclaration::builtin(mode);
            declaration.statements.insert(
                "conversation.exercises".into(),
                Statement::Value(json!([{
                    "name":"sample","scope":"session","max_turns":3,
                    "steps":[{"name":"start","instruction":"PRIVATE-STEP","repeat":2}]
                }])),
            );
            declaration.statements.insert(
                "condition.level".into(),
                Statement::Value(json!({
                    "name":"capacity","minimum":0.0,"maximum":1.0,"initial":0.0,
                    "signals":{"ambient":{"source":"surroundings","at_zero":0.0,"at_one":1.0,
                        "ambient":{"value":0.0,"confidence":1.0}}},
                    "zones":[{"name":"open","from":0.0},{"name":"narrow","from":0.5,"limit":1}]
                })),
            );
            declaration.statements.insert(
                "condition.frames".into(),
                Statement::Value(json!({"initial":"plain","disclosed":false,"revisable":true,
                    "choices":{"plain":"Be concise.","hidden-alternative":"FRAME-CUE"}})),
            );
            let profile = declaration.resolve(32)?;
            let snapshot = ConfigSnapshot::parse_with_sources(
                None,
                None,
                &project,
                None,
                None,
                None,
                &[],
                InvocationOverrides::default(),
            )?;
            let config = Config {
                mode,
                provider: "demo".into(),
                model: "demo".into(),
                dream_every: 0,
                dream_on_exit: false,
                ..Config::default()
            };
            let mut harness = kuru_runtime::Harness::new_with_test_profile(
                config,
                &project,
                memory.clone(),
                Arc::new(Pending),
                None,
                profile,
            )
            .await?;
            harness.use_reviewed_profiles(snapshot.prompt_catalog());
            kuru::ui::run(harness, vec![]).await?;
            memory.close().await
        }))
}

fn start(sandbox: &Sandbox, cache: &std::path::Path) -> Result<Terminal> {
    let args = [
        "--exact",
        "queue::conversation::exercise_terminal_child",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ];
    let binary = std::env::current_exe()?;
    #[cfg(unix)]
    let mut terminal = {
        let mut command = std::process::Command::new(binary);
        command
            .args(args)
            .env("KURU_DOLT_CACHE", cache)
            .env("KURU_TEST_EXERCISE_PROJECT", &sandbox.project)
            .env("KURU_TEST_EXERCISE_DATA", &sandbox.data)
            .env("KURU_REDUCED_MOTION", "1")
            .env("XDG_CONFIG_HOME", sandbox.root.path().join("config"))
            .env("TERM", "xterm-256color");
        let mut terminal = Terminal::spawn(command, 24, 80)?;
        terminal.wait_composer_frame(&["Profile default", "↵ send"], sandbox.startup_timeout)?;
        terminal
    };
    #[cfg(windows)]
    let mut terminal = {
        let mut environment = sandbox.environment.clone();
        environment.insert(
            "KURU_DOLT_CACHE".into(),
            cache.to_string_lossy().into_owned(),
        );
        environment.insert(
            "KURU_TEST_EXERCISE_PROJECT".into(),
            sandbox.project.to_string_lossy().into_owned(),
        );
        environment.insert(
            "KURU_TEST_EXERCISE_DATA".into(),
            sandbox.data.to_string_lossy().into_owned(),
        );
        environment.insert("KURU_REDUCED_MOTION".into(), "1".into());
        if let Ok(prepared) = std::env::var("KURU_TEST_SUPERVISOR_PREPARED") {
            environment.insert("KURU_TEST_SUPERVISOR_PREPARED".into(), prepared);
        }
        let mut terminal = Terminal::spawn(
            &sandbox.root.join("exercise"),
            json!({
                "mode":"app","binary":binary,"args":args,"environment":environment,"cwd":sandbox.project,
            }),
            24,
            80,
        )?;
        terminal.frame_text(&["Profile default", "↵ send"], sandbox.startup)?;
        terminal
    };
    terminal.send(b"/profile brief\r")?;
    frame(&mut terminal, &["Profile brief", "↵ send"])?;
    terminal.send(b"/condition\r")?;
    frame(&mut terminal, &["capacity 0.000", "Frame plain", "↵ send"])?;
    terminal.send(b"/condition signal ambient 0.8 1\r")?;
    frame(
        &mut terminal,
        &[
            "estimate 0.800",
            "confidence 1.000",
            "narrow from",
            "↵ send",
        ],
    )?;
    terminal.send(b"/condition frame hidden-alternative\r")?;
    frame(
        &mut terminal,
        &["Frame hidden-alternative", "FRAME-CUE", "↵ send"],
    )?;
    Ok(terminal)
}

fn running(terminal: &mut Terminal, width: u16) -> Result<()> {
    frame(
        terminal,
        &[
            "Profile brief",
            "Exercise sample",
            "start",
            "Ctrl+Q or /exercise exit",
            "↵ send",
        ],
    )?;
    let screen = terminal.screen();
    ensure!(!screen.contains("PRIVATE-STEP") && !screen.contains("BRIEF-REGISTER"));
    if let Some(target) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
        std::fs::create_dir_all(&target)?;
        std::fs::write(
            PathBuf::from(target).join(format!("exercise-{width}.txt")),
            screen,
        )?;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_profile_and_exercise_show_the_exit_and_stop_busy_dispatch() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let cache = test_support::warmed_cache_dir().await?;
        let sandbox = Sandbox::with_cache(&cache)?;
        let directory = sandbox.project.join(".kuru/profiles");
        std::fs::create_dir_all(&directory)?;
        std::fs::write(
            directory.join("brief.md"),
            "---\nname: brief\ndescription: Test register\n---\nBRIEF-REGISTER",
        )?;
        let mut terminal = start(&sandbox, &cache)?;
        terminal.send(b"/exercise sample\r")?;
        running(&mut terminal, 80)?;
        terminal.send(b"/exercise exit\r")?;
        frame(&mut terminal, &["Exercise sample · exited", "↵ send"])?;
        ensure!(!terminal.screen().contains("Ctrl+Q or /exercise exit"));
        terminal.resize(36, 120)?;
        terminal.send(b"/exercise sample\r")?;
        running(&mut terminal, 120)?;
        terminal.send(b"start the turn\r")?;
        frame(
            &mut terminal,
            &["EXERCISE_WAITING", "Ctrl+Q or /exercise exit"],
        )?;
        #[cfg(unix)]
        terminal.send(b"\x11")?;
        #[cfg(windows)]
        terminal.committed_key(
            crossterm::event::KeyCode::Char('q'),
            crossterm::event::KeyModifiers::CONTROL,
        )?;
        frame(&mut terminal, &["Exercise sample · exited", "↵ send"])?;
        let settled = terminal.screen();
        ensure!(
            !settled.contains("EXERCISE_WAITING") && !settled.contains("Ctrl+Q or /exercise exit"),
            "{settled}"
        );
        terminal.send(b"/quit\r")?;
        finish(&mut terminal)
    })
    .await
}
