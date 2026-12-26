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

#[path = "conversation/clipboard.rs"]
mod clipboard;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Example {
    Exercise,
    Public,
    Task,
    Clipboard,
}

struct Scripted(Example);

#[async_trait::async_trait]
impl Provider for Scripted {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        Ok(vec![])
    }

    async fn stream(&self, request: CompletionRequest, sink: &mut dyn ProviderSink) -> Result<()> {
        if self.0 == Example::Task {
            let actor = request.actor.rsplit('/').next().unwrap_or_default();
            let speaking = request.instructions.contains("Phase: speak and act");
            let opening = request
                .messages
                .iter()
                .rev()
                .take(request.current_message_count.unwrap_or_default())
                .any(|m| m.plain_text() == Some("Check status"));
            if actor != "north" {
                ensure!(!serde_json::to_string(&request)?.contains("CHECK-ONLY-NORTH"));
            }
            let calls = match (actor, opening) {
                ("north", true) => vec![kuru_core::ToolCall {
                    id: "read1".into(),
                    name: "file_read".into(),
                    arguments: json!({"path":"CHECK-ONLY-NORTH"}),
                }],
                ("south", true) => vec![kuru_core::ToolCall {
                    id: "bid1".into(),
                    name: "state_report".into(),
                    arguments: json!({"activation":0.8,"note":"Offer another way"}),
                }],
                _ => vec![],
            };
            let answer = if speaking {
                ensure!(actor == "south", "unexpected speaker {actor}");
                "South answered"
            } else {
                "draft"
            };
            return sink
                .emit(ProviderEvent::Completed(Completion::from_legacy(
                    answer, calls, 2, 1,
                )))
                .await;
        }
        if self.0 == Example::Public {
            let text = if request.actor == "observer" {
                ensure!(request.tools.is_empty());
                "A process observation"
            } else if request.instructions.contains("Phase: public exchange") {
                "Second reply"
            } else if request.instructions.contains("Phase: speak and act") {
                "Public words"
            } else {
                "DRAFT-MARKER"
            };
            return sink
                .emit(ProviderEvent::Completed(Completion::from_legacy(
                    text,
                    vec![],
                    2,
                    1,
                )))
                .await;
        }
        ensure!(request.instructions.contains("BRIEF-REGISTER"));
        let exercise = request.instructions.contains("PRIVATE-STEP");
        if exercise {
            ensure!(!request.instructions.contains("Current internal matter"));
        }
        ensure!(request.instructions.contains("FRAME-CUE"));
        ensure!(!request.instructions.contains("hidden-alternative"));
        ensure!(!request.instructions.contains("polarization"));
        ensure!(request.tools.iter().any(|tool| tool.name == "relate"
            && tool.parameters["properties"]["kind"]["enum"] == json!(["chorus"])));
        if request.instructions.contains("Phase: speak and act") {
            let expected: &[&str] = if exercise {
                &[
                    "temporary chorus",
                    "starting",
                    "replying",
                    "first_to_others",
                ]
            } else {
                &["Current internal matter: clarify."]
            };
            for &label in expected {
                ensure!(
                    request.instructions.contains(label),
                    "missing interaction label {label}"
                );
            }
            sink.emit(ProviderEvent::TextDelta {
                item_id: "controlled".into(),
                output_index: 0,
                content_index: 0,
                source: TextDeltaSource::OutputText,
                text: if exercise {
                    "EXERCISE_WAITING"
                } else {
                    "PROCEDURE_WAITING"
                }
                .into(),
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

fn test_declaration(mode: Mode, example: Example) -> ModeDeclaration {
    if example == Example::Task {
        let mut declaration = ModeDeclaration::empty(mode);
        let parts = ["north", "east", "south"].map(|id| kuru_core::Part {
            id: id.into(),
            name: id.into(),
            role: id.into(),
            active: true,
            instruction: kuru_core::canonical_peer_instruction("Follow the request").unwrap(),
        });
        for (key, value) in [
            ("roles.seeds", json!(parts)),
            (
                "flow.participation",
                json!({"shape":{"shortlist":{"k":2,"scope":"initial","returns":{"after":1},"joins":"all"}}}),
            ),
            (
                "flow.opening",
                json!({"cues":[
                    {"phrases":["check status"],"invite":["north","east"]},
                    {"observed":"blocked","invite":["south"]}
                ]}),
            ),
            ("facing.source", json!("bid")),
        ] {
            declaration
                .statements
                .insert(key.into(), Statement::Value(value));
        }
        return declaration;
    }
    if example == Example::Public {
        let mut declaration = ModeDeclaration::empty(mode);
        let parts = ["north", "east", "south", "west", "centre"].map(|id| kuru_core::Part {
            id: id.into(),
            name: id.into(),
            role: id.into(),
            instruction: kuru_core::canonical_peer_instruction(&format!("Work as {id}.")).unwrap(),
            active: true,
        });
        for (key, value) in [
            ("roles.seeds", json!(parts)),
            (
                "expression.voices",
                json!({
                    "north":{"as":"whole"},
                    "east":{"as":"when_addressed"},
                    "south":{"as":"on_behalf","of":"west"},
                    "west":{"as":"group","members":["west","east"]},
                    "centre":{"as":"exchange","with":"north"}
                }),
            ),
            (
                "expression.faces",
                json!({"north":{"name":"calm","outward":0.25,"concealment":0.5,"initial":"off"}}),
            ),
            ("expression.observer", json!("process")),
        ] {
            declaration
                .statements
                .insert(key.into(), Statement::Value(value));
        }
        return declaration;
    }
    // Supply our own vocabulary without inheriting a shipped role’s
    // guidance to propose a polarization that this fixture does not offer.
    let mut declaration = ModeDeclaration::reference(mode);
    let parts = kuru_core::ModeProfile::builtin(mode).roles.seeds();
    declaration.statements.insert(
        "attention.order".into(),
        Statement::Value(json!({"by":"fixed","matters":[{"name":"clarify","part":parts[0].id}]})),
    );
    declaration.statements.insert(
        "attention.procedure".into(),
        Statement::Value(
            json!({"name":"review","scope":"shared","max_turns":2,"steps":[
                {"name":"first","instruction":"clarify","repeat":2}
            ]}),
        ),
    );
    declaration.statements.insert(
        "peering.relationships".into(),
        Statement::Value(json!({"chorus":{
            "instruction":"Answer as one trio.",
            "sides":{"first":"starting","others":"replying"},
            "direction":"first_to_others","min_members":3,"max_members":3
        }})),
    );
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
    declaration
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
            let example = match std::env::var("KURU_TEST_PUBLIC_FORMS").as_deref() {
                Ok("1") => Example::Public,
                Ok("task") => Example::Task,
                Ok("clipboard") => Example::Clipboard,
                _ => Example::Exercise,
            };
            let declaration = test_declaration(mode, example);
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
            let provider: Arc<dyn Provider> = if example == Example::Clipboard {
                clipboard::private_source()
            } else {
                Arc::new(Scripted(example))
            };
            let mut harness = kuru_runtime::Harness::new_with_test_profile(
                config,
                &project,
                memory.clone(),
                provider,
                None,
                profile,
            )
            .await?;
            harness.use_reviewed_profiles(snapshot.prompt_catalog());
            kuru::ui::run(harness, vec![]).await?;
            memory.close().await
        }))
}

fn launch(sandbox: &Sandbox, cache: &std::path::Path, example: Example) -> Result<Terminal> {
    let public = match example {
        Example::Public => "1",
        Example::Task => "task",
        Example::Clipboard => "clipboard",
        Example::Exercise => "0",
    };
    let args = [
        "--exact",
        "queue::conversation::exercise_terminal_child",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ];
    let binary = std::env::current_exe()?;
    #[cfg(unix)]
    let terminal = {
        let mut command = std::process::Command::new(binary);
        command
            .args(args)
            .env("KURU_DOLT_CACHE", cache)
            .env("KURU_TEST_PUBLIC_FORMS", public)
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
    let terminal = {
        let mut environment = sandbox.environment.clone();
        environment.insert("KURU_TEST_PUBLIC_FORMS".into(), public.into());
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
    Ok(terminal)
}

fn start(sandbox: &Sandbox, cache: &std::path::Path) -> Result<Terminal> {
    let mut terminal = launch(sandbox, cache, Example::Exercise)?;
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
        terminal.send(b"/procedure\r")?;
        frame(
            &mut terminal,
            &[
                "Procedure review",
                "first",
                "Shared across sessions",
                "Ctrl+Q or /procedure stop",
                "↵ send",
            ],
        )?;
        for width in [80u16, 120] {
            if width == 120 {
                terminal.resize(36, 120)?;
            }
            frame(
                &mut terminal,
                &[
                    "Procedure review",
                    "first",
                    "Ctrl+Q or /procedure stop",
                    "↵ send",
                ],
            )?;
            if let Some(target) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
                std::fs::create_dir_all(&target)?;
                std::fs::write(
                    PathBuf::from(target).join(format!("procedure-{width}.txt")),
                    terminal.screen(),
                )?;
            }
        }
        terminal.send(b"start internal work\r")?;
        frame(
            &mut terminal,
            &["PROCEDURE_WAITING", "Ctrl+Q or /procedure stop"],
        )?;
        #[cfg(unix)]
        terminal.send(b"\x11")?;
        #[cfg(windows)]
        terminal.committed_key(
            crossterm::event::KeyCode::Char('q'),
            crossterm::event::KeyModifiers::CONTROL,
        )?;
        frame(&mut terminal, &["Procedure review · exited", "↵ send"])?;
        ensure!(!terminal.screen().contains("PROCEDURE_WAITING"));
        terminal.resize(24, 80)?;
        terminal.send(b"/relate chorus Desire,Reality,Standards\r")?;
        frame(&mut terminal, &["Activated chorus", "↵ send"])?;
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
        terminal.send(b"/condition reset\r")?;
        frame(
            &mut terminal,
            &[
                "Condition reset · Session",
                "capacity 0.000",
                "Frame plain",
                "↵ send",
            ],
        )?;
        terminal.send(b"/quit\r")?;
        finish(&mut terminal)
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_public_forms_name_every_speaker_and_keep_the_persons_view_separate() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let cache = test_support::warmed_cache_dir().await?;
        let sandbox = Sandbox::with_cache(&cache)?;
        let mut terminal = launch(&sandbox, &cache, Example::Public)?;
        for (id, form) in [
            ("north", "north · as the whole"),
            ("east", "east · as self"),
            ("south", "south · for west"),
            ("west", "west · group west, east"),
            ("centre", "centre ↔ north"),
        ] {
            terminal.send(format!("/focus {id}\r").as_bytes())?;
            frame(&mut terminal, &[&format!("Speaking focus: {id}"), "↵ send"])?;
            terminal.send(b"Reply in public\r")?;
            frame(&mut terminal, &[form, "Public words", "↵ send"])?;
            let screen = terminal.screen();
            ensure!(!screen.contains("DRAFT-MARKER"), "{screen}");
            if id == "centre" {
                ensure!(screen.contains("Second reply"), "{screen}");
            }
            if let Some(target) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
                std::fs::create_dir_all(&target)?;
                std::fs::write(
                    PathBuf::from(target).join(format!("public-{id}.txt")),
                    screen,
                )?;
            }
        }
        terminal.send(b"/drivers 3\r")?;
        frame(
            &mut terminal,
            &["Public speaker · south", "south · for west", "↵ send"],
        )?;
        terminal.send(b"/face north identify\r")?;
        frame(
            &mut terminal,
            &["north · calm", "taken as the whole", "↵ send"],
        )?;
        terminal.send(b"/face north drop\r")?;
        frame(&mut terminal, &["north · calm · off", "↵ send"])?;
        terminal.send(b"/observe\r")?;
        frame(
            &mut terminal,
            &[
                "Observation · for you only",
                "A process observation",
                "↵ send",
            ],
        )?;
        terminal.send(b"/quit\r")?;
        finish(&mut terminal)
    })
    .await
}

#[tokio::test]
async fn native_task_check_names_the_invitation_and_keeps_the_result_private() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = SERIAL.lock().await;
        let cache = test_support::warmed_cache_dir().await?;
        let sandbox = Sandbox::with_cache(&cache)?;
        let mut terminal = launch(&sandbox, &cache, Example::Task)?;
        terminal.resize(56, 128)?;
        frame(&mut terminal, &["3 parts", "↵ send"])?;
        terminal.send(b"Check status\r")?;
        frame(
            &mut terminal,
            &[
                "South answered",
                "joined by task check",
                "Task cue 2",
                "↵ send",
            ],
        )?;
        for (rows, cols) in [(56, 128), (24, 80)] {
            if cols == 80 {
                terminal.resize(rows, cols)?;
                frame(&mut terminal, &["South answered", "↵ send"])?;
            }
            if let Some(dir) = std::env::var_os("KURU_VISUAL_ARTIFACTS") {
                std::fs::create_dir_all(&dir)?;
                std::fs::write(
                    PathBuf::from(dir).join(format!("task-check-{cols}.txt")),
                    terminal.screen(),
                )?;
            }
        }
        terminal.send(b"/quit\r")?;
        finish(&mut terminal)
    })
    .await
}
