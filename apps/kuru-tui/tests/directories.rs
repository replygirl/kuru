#![cfg(test)]

use kuru_delivery::command::BlockingCommand as Command;
use std::path::Path;

#[cfg(windows)]
#[path = "support/memory.rs"]
mod memory;

fn isolated(root: &Path, project: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kuru"));
    #[cfg(windows)]
    command.fixture_allow_independent_service();
    command
        .env_clear()
        .current_dir(root)
        .arg("-C")
        .arg(project)
        .args(["--provider", "demo", "--no-dream"])
        .env("PATH", "")
        .env("TMPDIR", root)
        .env("TMP", root)
        .env("TEMP", root);
    // The owner open timeline gate travels with the coverage destination.
    for key in ["SystemRoot", "LLVM_PROFILE_FILE", "KURU_OPEN_TIMELINE"] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    command
}

fn text(command: &mut Command) -> String {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn explicit_and_xdg_directories_work_without_an_ambient_home() {
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("project 日本語");
    std::fs::create_dir(&project).unwrap();
    let config_home = root.path().join("config override");
    std::fs::create_dir_all(config_home.join("kuru")).unwrap();
    std::fs::write(config_home.join("kuru/config.toml"), "mode = 'freudian'\n").unwrap();
    let explicit = root.path().join("explicit.toml");
    std::fs::write(&explicit, "mode = 'jungian'\n").unwrap();
    let mut command = isolated(root.path(), &project);
    command
        .env("XDG_CONFIG_HOME", &config_home)
        .env("XDG_DATA_HOME", root.path().join("data override"));
    assert!(text(command.arg("config")).contains("mode = \"freudian\""));
    let mut command = isolated(root.path(), &project);
    command
        .arg("--config")
        .arg(&explicit)
        .arg("--data-dir")
        .arg("relative state")
        .arg("config");
    assert!(text(&mut command).contains("mode = \"jungian\""));
    assert!(
        !root.path().join("relative state").exists(),
        "configuration inspection must not provision memory"
    );
    let failure = isolated(root.path(), &project)
        .arg("config")
        .output()
        .unwrap();
    assert!(!failure.status.success());
    assert!(String::from_utf8_lossy(&failure.stderr).contains("--data-dir"));
}

#[cfg(windows)]
#[test]
fn native_path_selection_preserves_drive_and_unc_roots_and_uses_the_invocation_directory() {
    use clap::Parser;
    use kuru::cli::{Cli, paths};
    use kuru_platform::fs::Directory;
    use std::ffi::OsStr;

    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("different workspace");
    std::fs::create_dir(&project).unwrap();
    let select = |data: &Path| {
        let cli = Cli::try_parse_from([
            OsStr::new("kuru"),
            OsStr::new("-C"),
            project.as_os_str(),
            OsStr::new("--data-dir"),
            data.as_os_str(),
            OsStr::new("config"),
        ])
        .unwrap();
        paths(&cli).unwrap().1
    };
    let absolute = root.path().join("drive state 日本語");
    assert_eq!(select(&absolute), absolute);
    let state = Directory::ensure_private(&select(&absolute)).unwrap();
    assert_eq!(
        state.path().canonicalize().unwrap(),
        absolute.canonicalize().unwrap()
    );

    let relative = Path::new("relative state");
    assert_eq!(
        select(relative),
        std::env::current_dir().unwrap().join(relative)
    );
    assert_ne!(select(relative), project.join(relative));

    for network in [
        r"\\kuru-invalid-server\share\state",
        r"\\?\UNC\kuru-invalid-server\share\state",
    ] {
        let selected = select(Path::new(network));
        assert_eq!(
            selected,
            Path::new(network),
            "UNC became local relative state"
        );
        assert_eq!(
            Directory::ensure_private(&selected).unwrap_err().kind(),
            std::io::ErrorKind::InvalidInput,
            "unsupported UNC state must fail before any network filesystem access"
        );
    }
}

#[cfg(windows)]
#[test]
fn native_roaming_and_local_defaults_and_explicit_precedence_survive_real_reopen() {
    let temporary = kuru_memory::test_support::tempdir().unwrap();
    let root_path = temporary.path().to_owned();
    let local = root_path.join("Local space");
    let override_data = root_path.join("explicit native data");
    let mut root = memory::ServiceCleanup::new(temporary, &local.join("kuru"));
    root.add_data(&override_data);
    let project = root.path().join("workspace 日本語");
    std::fs::create_dir(&project).unwrap();
    let roaming = root.path().join("Roaming space");
    std::fs::create_dir_all(roaming.join("kuru")).unwrap();
    let config = format!(
        "mode = 'freudian'\n[memory]\noffline = true\ncache_dir = {}\n",
        toml::Value::String(
            kuru_memory::test_support::cache_dir()
                .unwrap()
                .to_str()
                .unwrap()
                .into()
        )
    );
    std::fs::write(roaming.join("kuru/config.toml"), &config).unwrap();
    let native = || {
        let mut command = isolated(root.path(), &project);
        // Windows environment keys are case-insensitive.
        command.env("appdata", &roaming).env("localappdata", &local);
        command
    };
    assert!(text(native().arg("config")).contains("mode = \"freudian\""));
    let session: serde_json::Value = serde_json::from_str(&text(native().args([
        "run",
        "Keep this native session",
        "--json",
    ])))
    .unwrap();
    assert!(local.join("kuru/memory").is_dir());
    let sessions: serde_json::Value =
        serde_json::from_str(&text(native().arg("sessions"))).unwrap();
    assert!(
        sessions
            .as_array()
            .unwrap()
            .iter()
            .any(|saved| saved["id"] == session["session"])
    );

    let xdg = root.path().join("XDG choice");
    std::fs::create_dir_all(xdg.join("kuru")).unwrap();
    std::fs::write(
        xdg.join("kuru/config.toml"),
        config.replace("freudian", "jungian"),
    )
    .unwrap();
    assert!(
        text(native().env("XDG_CONFIG_HOME", &xdg).arg("config")).contains("mode = \"jungian\"")
    );
    let explicit = root.path().join("explicit.toml");
    std::fs::write(&explicit, "mode = 'polyvagal'\n").unwrap();
    assert!(
        text(
            native()
                .env("XDG_CONFIG_HOME", &xdg)
                .arg("--config")
                .arg(&explicit)
                .arg("config")
        )
        .contains("mode = \"polyvagal\"")
    );
    text(
        native()
            .env("XDG_DATA_HOME", root.path().join("unused data"))
            .env("KURU_DATA_DIR", &override_data)
            .args(["run", "Use configured data"]),
    );
    assert!(override_data.join("memory").is_dir());
    assert!(!root.path().join("unused data").exists());

    let profile = root.path().join("Profile fallback");
    std::fs::create_dir_all(profile.join("AppData/Roaming/kuru")).unwrap();
    std::fs::write(profile.join("AppData/Roaming/kuru/config.toml"), config).unwrap();
    assert!(
        text(
            isolated(root.path(), &project)
                .env("USERPROFILE", &profile)
                .arg("config")
        )
        .contains("mode = \"freudian\"")
    );
}

#[test]
fn local_user_selection_preserves_old_paths_and_rejects_redirects() -> anyhow::Result<()> {
    use kuru_platform::fs::Directory;
    use std::io::Write;

    let temporary = tempfile::tempdir()?;
    let root = temporary.path();
    let project = root.join("project");
    let private = root.join("config/kuru");
    let state = root.join("state");
    std::fs::create_dir(&project)?;
    std::fs::create_dir_all(&private)?;
    let original = private.join("config.toml");
    std::fs::write(&original, "mode = 'jungian'\n")?;
    let command = || {
        let mut cmd = isolated(root, &project);
        cmd.env("XDG_CONFIG_HOME", root.join("config"))
            .env("KURU_DATA_DIR", &state);
        cmd
    };
    let run = |args: &[&str]| text(command().args(args));
    assert!(run(&["profiles"]).contains("Local user  default"));
    let alias = root.join("alias.toml");
    std::fs::hard_link(&original, &alias)?;
    assert!(run(&["config"]).contains("mode = \"jungian\""));
    std::fs::remove_file(&alias)?;
    assert!(!state.exists() && !private.join("kuru.ids").exists());
    for bad in [
        "",
        ".",
        "..",
        "Upper",
        "a/../b",
        "x\\y",
        "ø",
        "_user",
        "5",
        &"a".repeat(33),
    ] {
        let output = command().args(["profiles", "use", bad]).output()?;
        assert!(!output.status.success(), "invalid name {bad:?}");
    }
    assert!(!private.join("kuru.ids").exists());

    let selection = Directory::ensure_private(&private.join("kuru.ids/selection"))?;
    selection
        .create_new("active".as_ref())?
        .write_all(&[b'a'; 33])?;
    assert!(!command().arg("profiles").output()?.status.success());
    assert!(run(&["--profile", "default", "profiles"]).contains("Local user  default"));
    assert!(run(&["profiles", "use", "robin"]).contains("Remembered user  robin"));
    let report = run(&["profiles"]);
    assert!(report.contains("Local user  robin") && report.contains("u-robin"));
    let refusal = isolated(root, &project)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", &state)
        .args(["memory", "--personal", "purge"])
        .output()?;
    assert!(!refusal.status.success());
    assert!(
        String::from_utf8(refusal.stderr)?
            .contains("`kuru --profile robin memory --personal purge --yes`")
    );
    assert!(!state.exists());
    let named = private.join("kuru.ids/u-robin");
    Directory::ensure_private(&named)?;
    let config = named.join("config.toml");
    std::fs::write(&config, "mode = 'freudian'\n")?;
    assert!(run(&["config"]).contains("mode = \"freudian\""));
    assert!(run(&["config", "--profile", "default"]).contains("mode = \"jungian\""));
    assert!(run(&["profiles"]).contains("Local user  robin"));

    let reject = |user: &str, path: &Path| -> anyhow::Result<()> {
        let output = command()
            .args(["--profile", user, "--config"])
            .arg(path)
            .arg("config")
            .output()?;
        assert!(
            !output.status.success(),
            "explicit cross-user input {path:?}"
        );
        Ok(())
    };
    reject("robin", &original)?;
    reject("default", &config)?;
    reject("ash", &config)?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&config, &alias)?;
        reject("default", &alias)?;
        std::fs::remove_file(&alias)?;
    }
    std::fs::hard_link(&config, &alias)?;
    reject("default", &alias)?;
    std::fs::remove_file(&alias)?;

    // A dotfile manager can retain an ordinary hard-linked default file.
    // This stays distinct from a second name for the other user's file.
    std::fs::hard_link(&original, &alias)?;
    assert!(run(&["--profile", "default", "config"]).contains("mode = \"jungian\""));
    let explicit = command()
        .args(["--profile", "default", "--config"])
        .arg(&alias)
        .arg("config")
        .output()?;
    assert!(!explicit.status.success());
    assert!(String::from_utf8_lossy(&explicit.stderr).contains("hard links"));
    reject("robin", &alias)?;
    std::fs::remove_file(&original)?;
    std::fs::hard_link(&config, &original)?;
    assert!(
        !command()
            .args(["--profile", "default", "config"])
            .output()?
            .status
            .success()
    );
    std::fs::remove_file(&original)?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&config, &original)?;
        assert!(
            !command()
                .args(["--profile", "default", "config"])
                .output()?
                .status
                .success()
        );
        std::fs::remove_file(&original)?;
        std::os::unix::fs::symlink(root.join("missing.toml"), &original)?;
        assert!(!run(&["--profile", "default", "config"]).contains("mode = \"jungian\""));
        std::fs::remove_file(&original)?;
        std::fs::hard_link(&alias, root.join("managed.toml"))?;
        std::os::unix::fs::symlink(&alias, &original)?;
        assert!(run(&["--profile", "default", "config"]).contains("mode = \"jungian\""));
        std::fs::remove_file(&original)?;
    }
    std::fs::rename(&alias, &original)?;
    std::fs::write(&alias, "mode = 'jungian'\n")?;
    assert!(
        text(command().arg("--config").arg(&alias).arg("config")).contains("mode = \"jungian\"")
    );
    for relative in ["kuru.ids/u-robin", "KURU.IDS/u-ash/data"] {
        let data = state.join(relative);
        assert!(
            !command()
                .arg("--data-dir")
                .arg(&data)
                .arg("profiles")
                .output()?
                .status
                .success()
        );
        assert!(
            !command()
                .env("KURU_DATA_DIR", data)
                .arg("profiles")
                .output()?
                .status
                .success()
        );
    }
    assert!(!state.exists());
    std::fs::rename(&config, named.join("saved.toml"))?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(named.join("missing.toml"), &config)?;
        assert!(!command().arg("config").output()?.status.success());
        assert!(run(&["profiles"]).contains("Local user  robin"));
        std::fs::remove_file(&config)?;
    }
    std::fs::create_dir(&config)?;
    assert!(!command().arg("config").output()?.status.success());
    assert!(run(&["--profile", "default", "config"]).contains("mode = \"jungian\""));
    std::fs::remove_dir(&config)?;
    std::fs::rename(named.join("saved.toml"), &config)?;
    std::fs::create_dir(project.join(".kuru"))?;
    std::fs::write(project.join(".kuru/config.toml"), "profile = 'ash'\n")?;
    assert!(!command().arg("config").output()?.status.success());
    assert!(run(&["profiles"]).contains("Local user  robin"));
    assert!(!private.join("kuru.ids/u-ash").exists());
    assert!(!state.exists());
    Ok(())
}
