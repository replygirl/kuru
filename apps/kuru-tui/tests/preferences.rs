#![cfg(test)]

use kuru_delivery::command::BlockingCommand as Command;
use kuru_memory::MemoryStore;
use std::{
    path::{Path, PathBuf},
    process::Output,
    sync::Arc,
};

use kuru_connectors::DemoProvider;
use kuru_core::{Config, Mode, ProjectPreferences};
use kuru_runtime::Harness;

#[path = "support/memory.rs"]
mod memory;

struct Sandbox {
    root: memory::ServiceCleanup,
    project: PathBuf,
    data: PathBuf,
}

impl Sandbox {
    /// A sandbox for a test inside a Tokio runtime, which every caller is.
    async fn warmed() -> Self {
        Self::with_cache(&kuru_memory::test_support::warmed_cache_dir().await.unwrap())
    }

    fn with_cache(cache: &std::path::Path) -> Self {
        let root = kuru_memory::test_support::tempdir().unwrap();
        let project = root.path().join("project");
        let data = root.path().join("data");
        std::fs::create_dir(&project).unwrap();
        memory::configuration_with(root.path(), cache).unwrap();
        Self {
            root: memory::ServiceCleanup::new(root, &data),
            project,
            data,
        }
    }

    fn command(&self) -> Command {
        self.command_for(&self.project, &self.data, "demo")
    }

    fn command_for(&self, project: &Path, data: &Path, provider: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kuru"));
        #[cfg(windows)]
        command.fixture_allow_independent_service();
        command
            .arg("-C")
            .arg(project)
            .arg("--data-dir")
            .arg(data)
            .args(["--provider", provider, "--no-dream"])
            .env("XDG_CONFIG_HOME", self.root.path().join("config"))
            // A failing test shows the stderr of every owner this elects.
            .env(
                kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                self.root.owner_diagnostic_path(),
            );
        command
    }

    fn run(&self, args: &[&str]) -> String {
        let output = self.command().args(args).output().unwrap();
        success(output)
    }

    fn config(&self, args: &[&str]) -> Config {
        toml::from_str(&success(
            self.command().args(args).arg("config").output().unwrap(),
        ))
        .unwrap()
    }

    /// Inspect saved preferences after the CLI commands have exited. Their
    /// managed service retires as soon as the last one exits, and its store's
    /// Dolt endpoint stays published until that close reaps Dolt, so a direct
    /// open could borrow a Dolt that is stopping. Await the owner's exit and
    /// inspect through the product's read-only path, which decides from the
    /// owner lock and opens this inspection's own generation.
    async fn preferences(&self) -> ProjectPreferences {
        let mut options = kuru_memory::test_support::warmed_open_options(
            self.data.clone(),
            kuru_runtime::project_scope(&self.project).unwrap(),
        )
        .await
        .unwrap();
        options.read_only = true;
        let exited = options.clone();
        tokio::task::spawn_blocking(move || memory::await_owner_exit(&exited))
            .await
            .unwrap()
            .unwrap();
        let (_, opening) = MemoryStore::open_managed_observed(
            options,
            self.project.canonicalize().unwrap(),
            PathBuf::from(env!("CARGO_BIN_EXE_kuru")),
        );
        let memory = opening.await.unwrap();
        let preferences = Harness::load_preferences(&memory, &self.project)
            .await
            .unwrap();
        memory.close().await.unwrap();
        preferences
    }

    async fn remember(&self) -> String {
        let options = kuru_memory::test_support::warmed_open_options(
            self.data.clone(),
            kuru_runtime::project_scope(&self.project).unwrap(),
        )
        .await
        .unwrap();
        let memory = MemoryStore::open(options).await.unwrap();
        let mut harness = Harness::new(
            Config {
                provider: "demo".into(),
                model: "demo".into(),
                ..Config::default()
            },
            &self.project,
            memory.clone(),
            Arc::new(DemoProvider),
            None,
        )
        .await
        .unwrap();
        harness.set_mode(Mode::Jungian).await.unwrap();
        harness
            .set_model("saved-model", Some("ultra".into()))
            .await
            .unwrap();
        let session = harness.session.id.clone();
        // Close, not drop: the CLI commands that follow elect an owner for this
        // data directory, and a dropped store would leave its live Dolt to a
        // detached reaper that can outlive the test.
        drop(harness);
        memory.close().await.unwrap();
        session
    }
}

fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[tokio::test]
async fn invocation_overrides_resume_and_other_projects_do_not_replace_saved_selections() {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await;
        let saved_session = sandbox.remember().await;
        std::fs::create_dir(sandbox.project.join(".kuru")).unwrap();
        let shared = sandbox.project.join(".kuru/config.toml");
        let shared_contents = "mode='ifs'\nmodel='team-model'\neffort='low'\n";
        std::fs::write(&shared, shared_contents).unwrap();
        let configured = sandbox.config(&[]);
        assert_eq!(configured.mode, Mode::Ifs);
        assert_eq!(configured.model, "team-model");
        assert_eq!(configured.effort.as_deref(), Some("low"));
        let saved = sandbox.preferences().await;
        assert_eq!(saved.mode, Some(Mode::Jungian));
        assert_eq!(saved.providers["demo"].model, "saved-model");
        assert_eq!(saved.providers["demo"].effort.as_deref(), Some("ultra"));

        let temporary = sandbox.config(&[
            "--mode",
            "freudian",
            "--model",
            "temporary",
            "--effort",
            "high",
        ]);
        assert_eq!(temporary.mode, Mode::Freudian);
        assert_eq!(temporary.model, "temporary");
        assert_eq!(temporary.effort.as_deref(), Some("high"));
        let changed_model = sandbox.config(&["--model", "temporary"]);
        assert_eq!(changed_model.effort.as_deref(), Some("low"));
        assert_eq!(sandbox.preferences().await, saved);

        let local = sandbox.root.path().join("invocation.toml");
        std::fs::write(
            &local,
            "mode='polyvagal'\nmodel='local-model'\neffort='medium'\n",
        )
        .unwrap();
        let local_config = sandbox.config(&["--config", local.to_str().unwrap()]);
        assert_eq!(local_config.mode, Mode::Polyvagal);
        assert_eq!(local_config.model, "local-model");
        assert_eq!(local_config.effort.as_deref(), Some("medium"));
        sandbox.run(&["--mode", "freudian", "run", "temporary invocation"]);
        sandbox.run(&[
            "--config",
            local.to_str().unwrap(),
            "run",
            "local invocation",
        ]);
        sandbox.run(&["run", "saved preference invocation"]);
        sandbox.run(&[
            "--resume",
            &saved_session,
            "--mode",
            "ifs",
            "run",
            "resume own framework",
        ]);
        assert_eq!(sandbox.preferences().await, saved);
        let sessions: Vec<kuru_runtime::Session> =
            serde_json::from_str(&sandbox.run(&["sessions"])).unwrap();
        assert!(sessions.iter().any(
            |session| session.mode == Mode::Freudian && session.label == "temporary invocation"
        ));
        assert!(
            sessions
                .iter()
                .any(|session| session.mode == Mode::Polyvagal
                    && session.label == "local invocation")
        );
        assert!(sessions.iter().any(|session| session.mode == Mode::Jungian
            && session.label == "saved preference invocation"));
        assert!(sessions.iter().any(|session| session.id == saved_session
            && session.mode == Mode::Jungian
            && session.turns == 1));
        assert_eq!(std::fs::read_to_string(&shared).unwrap(), shared_contents);

        let other = sandbox.root.path().join("other-project");
        std::fs::create_dir(&other).unwrap();
        let other_config: Config = toml::from_str(&success(
            sandbox
                .command_for(&other, &sandbox.data, "demo")
                .arg("config")
                .output()
                .unwrap(),
        ))
        .unwrap();
        assert_eq!(other_config.mode, Mode::Ifs);
        assert_eq!(other_config.model, "auto");
        assert!(other_config.effort.is_none());
        let api_config: Config = toml::from_str(&success(
            sandbox
                .command_for(&sandbox.project, &sandbox.data, "responses")
                .arg("config")
                .output()
                .unwrap(),
        ))
        .unwrap();
        assert_eq!(api_config.model, "team-model");
        assert_eq!(api_config.effort.as_deref(), Some("low"));

        #[cfg(unix)]
        {
            let alias = sandbox.root.path().join("project-alias");
            std::os::unix::fs::symlink(&sandbox.project, &alias).unwrap();
            let alias_config: Config = toml::from_str(&success(
                sandbox
                    .command_for(&alias, &sandbox.data, "demo")
                    .arg("config")
                    .output()
                    .unwrap(),
            ))
            .unwrap();
            assert_eq!(alias_config, configured);
        }
    })
    .await
}

#[tokio::test]
async fn launch_and_resume_keep_the_working_directory_with_contained_private_state() {
    kuru_memory::test_support::closing(async {
        let cache = kuru_memory::test_support::warmed_cache_dir().await.unwrap();
        let root = kuru_memory::test_support::tempdir().unwrap();
        memory::configuration_with(root.path(), &cache).unwrap();
        let workspace = root.path().to_path_buf();
        let data = workspace.join("kuru");
        let cleanup = memory::ServiceCleanup::new(root, &data);
        let invoke = |cwd: &Path, arguments: &[&str]| {
            let mut command = Command::new(env!("CARGO_BIN_EXE_kuru"));
            #[cfg(windows)]
            command.fixture_allow_independent_service();
            command
                .current_dir(cwd)
                .env_remove("KURU_DATA_DIR")
                .env_remove("KURU_MANAGED_CONFIG")
                .env("XDG_DATA_HOME", &workspace)
                .env("XDG_CONFIG_HOME", workspace.join("config"))
                .env(
                    kuru_memory::test_support::OWNER_DIAGNOSTIC_ENV,
                    cleanup.owner_diagnostic_path(),
                )
                .args(["--provider", "demo", "--no-dream"])
                .args(arguments)
                .output()
                .unwrap()
        };

        success(invoke(&workspace, &["config"]));
        assert!(!data.exists());
        std::fs::write(workspace.join("note.txt"), "workspace note").unwrap();
        let started: serde_json::Value = serde_json::from_str(&success(invoke(
            &workspace,
            &["run", "First turn in this directory", "--json"],
        )))
        .unwrap();
        let session = started["session"].as_str().unwrap();
        let resumed: serde_json::Value = serde_json::from_str(&success(invoke(
            &workspace,
            &[
                "--resume",
                session,
                "run",
                "Continue in this directory",
                "--json",
            ],
        )))
        .unwrap();
        assert_eq!(resumed["session"], session);
        assert!(
            success(invoke(
                &workspace,
                &["tool", "file_read", "--args", r#"{"path":"note.txt"}"#],
            ))
            .contains("workspace note")
        );

        std::fs::write(data.join("private-note.txt"), "synthetic private state").unwrap();
        let private_read = invoke(
            &workspace,
            &[
                "tool",
                "file_read",
                "--args",
                r#"{"path":"kuru/private-note.txt"}"#,
            ],
        );
        assert!(!private_read.status.success());
        assert!(String::from_utf8_lossy(&private_read.stderr).contains("private state path"));
        assert!(!String::from_utf8_lossy(&private_read.stdout).contains("synthetic private state"));
        let list = success(invoke(&workspace, &["tool", "file_list"]));
        assert!(list.contains("note.txt"));
        assert!(!list.contains("\"kuru\""));

        let inside: serde_json::Value = serde_json::from_str(&success(invoke(
            &data,
            &["run", "Conversation is still available", "--json"],
        )))
        .unwrap();
        assert_ne!(inside["session"], session);
        for directory in [&workspace, &data] {
            let scope = kuru_runtime::project_scope(directory).unwrap();
            assert!(MemoryStore::exists(&data, &scope).unwrap());
        }
        let inside_tools = success(invoke(&data, &["tools"]));
        assert!(!inside_tools.contains("\"file_read\""));
        assert!(!inside_tools.contains("\"file_list\""));
    })
    .await
}

#[tokio::test]
async fn an_explicit_framework_override_is_validated_against_its_own_part_budget() {
    kuru_memory::test_support::closing(async {
        let sandbox = Sandbox::warmed().await;
        sandbox.remember().await;
        let local = sandbox.root.path().join("small-pool.toml");
        std::fs::write(&local, "max_parts=3\n").unwrap();
        let config = sandbox.config(&["--config", local.to_str().unwrap(), "--mode", "freudian"]);
        assert_eq!(config.mode, Mode::Freudian);
        assert_eq!(config.max_parts, 3);
        sandbox.run(&[
            "--config",
            local.to_str().unwrap(),
            "--mode",
            "freudian",
            "run",
            "Use the smaller pool",
        ]);
        assert_eq!(sandbox.preferences().await.mode, Some(Mode::Jungian));
    })
    .await
}
