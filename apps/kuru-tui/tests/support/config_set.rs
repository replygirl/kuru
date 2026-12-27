use super::{Sandbox, git_fixture};
use std::{fs, path::Path};

fn git(root: &Path, args: &[&str]) -> String {
    let out = git_fixture(root, args);
    assert!(
        out.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn effective(env: &Sandbox) -> toml::Value {
    toml::from_str(&env.success(&["config"])).unwrap()
}

#[test]
fn config_set_preserves_project_settings_and_reports_file_precedence_without_opening_memory() {
    let env = Sandbox::fresh_cache();
    let dir = env.project.join(".kuru");
    fs::create_dir(&dir).unwrap();
    let project = dir.join("config.toml");
    let local = dir.join("config.local.toml");
    let prefix = "# shared\r\nallow_shell = true # retained\r\n";
    fs::write(&project, format!("{prefix}'model' = 'base' # name\r\n")).unwrap();
    env.success(&["trust", "approve", "--yes"]);
    for (key, value) in [
        ("model", "in-house/v2"),
        ("mode", "freudian"),
        ("effort", "deeper"),
    ] {
        let report = env.success(&["config", "set", key, value, "--project"]);
        assert!(
            report.contains(".kuru/config.toml") && report.contains("remembered"),
            "{report}"
        );
        assert_eq!(effective(&env)[key].as_str(), Some(value));
    }
    let first = fs::read_to_string(&project).unwrap();
    assert!(
        first.contains(&format!("{prefix}'model' = \"in-house/v2\" # name\r\n")),
        "{first}"
    );
    assert!(!local.exists());
    assert!(
        env.success(&["trust", "status"])
            .contains("Status: approved")
    );
    let report = env.success(&["config", "set", "effort", "--default"]);
    assert!(report.contains(".kuru/config.local.toml"), "{report}");
    assert_eq!(effective(&env)["effort"].as_bool(), Some(false));
    for (key, value) in [
        ("effort", "default"),
        ("mode", "jungian"),
        ("model", "a 'future' model"),
    ] {
        let report = env.success(&["config", "set", key, value, "--local"]);
        assert!(
            report.contains(".kuru/config.local.toml") && !report.contains("takes precedence"),
            "{report}"
        );
        assert_eq!(effective(&env)[key].as_str(), Some(value));
    }
    assert_eq!(fs::read_to_string(&project).unwrap(), first);
    let report = env.success(&["config", "set", "mode", "polyvagal", "--project"]);
    assert!(
        report.contains("config.local.toml") && report.contains("takes precedence"),
        "{report}"
    );
    assert_eq!(effective(&env)["mode"].as_str(), Some("jungian"));
    let report = env.success(&["--model", "override", "config", "set", "model", "next"]);
    assert!(report.contains("takes precedence"), "{report}");
    assert_eq!(effective(&env)["model"].as_str(), Some("next"));
    assert!(
        env.success(&["trust", "status"])
            .contains("Status: approved")
    );
    assert!(!env.data.join("memory").exists());
    assert!(
        !env.root
            .path()
            .join("fresh verified runtime cache")
            .exists()
    );
}

#[test]
fn config_set_rejects_invalid_or_managed_values_and_never_edits_authority() {
    let env = Sandbox::fresh_cache();
    let dir = env.project.join(".kuru");
    let config = dir.join("config.toml");
    let local = dir.join("config.local.toml");
    fs::create_dir(&dir).unwrap();
    let before = "model = 'required'\n# keep this\n";
    fs::write(&config, before).unwrap();
    let managed = env.root.path().join("managed.toml");
    fs::write(&managed, "[constraints]\nmodel='required'").unwrap();
    for args in [
        ["mode", "missing-mode", "--local"],
        ["model", "different", "--project"],
        ["model", "different", "--local"],
        ["mode", "--default", "--project"],
        ["effort", "", "--project"],
        ["allow_shell", "true", "--local"],
    ] {
        let out = env
            .command()
            .env("KURU_MANAGED_CONFIG", &managed)
            .args(["config", "set"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            !out.status.success() && !out.stderr.is_empty(),
            "{args:?} {out:?}"
        );
        assert_eq!(fs::read_to_string(&config).unwrap(), before);
        assert!(!local.exists());
    }
    let alias = dir.join("other");
    fs::hard_link(&config, &alias).unwrap();
    let out = env.run(&["config", "set", "model", "x", "--project"]);
    assert!(!out.status.success());
    assert_eq!(fs::read_to_string(&config).unwrap(), before);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&config, &local).unwrap();
        assert!(!env.run(&["config", "set", "model", "x"]).status.success());
        assert_eq!(fs::read_to_string(&config).unwrap(), before);
    }
}

#[test]
fn config_set_excludes_only_new_local_files_and_rejects_tracked_paths_even_after_deletion() {
    let env = Sandbox::fresh_cache();
    git(&env.project, &["init", "--quiet"]);
    let local = env.project.join(".kuru/config.local.toml");
    let exclude = env.project.join(".git/info/exclude");
    let ignore = env.project.join(".gitignore");
    fs::write(&ignore, "*.tmp\n").unwrap();
    fs::write(&exclude, "# no final newline").unwrap();
    git(&env.project, &["add", ".gitignore"]);
    let before = git(&env.project, &["ls-files", "--stage"]);
    let report = env.success(&["config", "set", "mode", "ifs"]);
    assert!(report.contains("info/exclude"), "{report}");
    assert_eq!(
        fs::read_to_string(&exclude).unwrap(),
        "# no final newline\n/.kuru/config.local.toml\n"
    );
    assert_eq!(fs::read_to_string(&ignore).unwrap(), "*.tmp\n");
    git(
        &env.project,
        &["check-ignore", "--quiet", ".kuru/config.local.toml"],
    );
    assert_eq!(before, git(&env.project, &["ls-files", "--stage"]));
    let before = fs::read(&local).unwrap();
    git(&env.project, &["add", "--force", ".kuru/config.local.toml"]);
    for exists in [true, false] {
        if !exists {
            fs::remove_file(&local).unwrap();
        }
        let out = env.run(&["config", "set", "model", "refuse"]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains("Git tracks"),
            "{out:?}"
        );
        if exists {
            assert_eq!(fs::read(&local).unwrap(), before);
        } else {
            assert!(!local.exists());
        }
    }
}

#[test]
fn config_set_respects_existing_ignore_rules_and_reports_private_exclusion_failure_after_save() {
    let env = Sandbox::fresh_cache();
    git(&env.project, &["init", "--quiet"]);
    let ignore = env.project.join(".gitignore");
    fs::write(&ignore, "/.kuru/config.local.toml\n").unwrap();
    let exclude = env.project.join(".git/info/exclude");
    let before = fs::read(&exclude).unwrap();
    let local = env.project.join(".kuru/config.local.toml");
    let report = env.success(&["config", "set", "effort", "deep"]);
    assert!(report.contains("already ignores"), "{report}");
    assert_eq!(fs::read(&exclude).unwrap(), before);
    fs::remove_file(&local).unwrap();
    fs::remove_file(&ignore).unwrap();
    fs::hard_link(&exclude, env.project.join("alias")).unwrap();
    let report = env.success(&["config", "set", "model", "preserved"]);
    assert!(
        report.contains("Warning") && report.contains("remains in place"),
        "{report}"
    );
    assert_eq!(effective(&env)["model"].as_str(), Some("preserved"));
    assert_eq!(fs::read(&exclude).unwrap(), before);
}

#[test]
fn config_set_uses_the_private_exclude_of_a_verified_linked_checkout() {
    let mut env = Sandbox::fresh_cache();
    let main = env.project.clone();
    git(&main, &["init", "--quiet"]);
    git(
        &main,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "core.hooksPath=/nonexistent",
            "commit",
            "--quiet",
            "--no-gpg-sign",
            "--allow-empty",
            "-m",
            "fixture",
        ],
    );
    git(
        &main,
        &[
            "-c",
            "core.hooksPath=/nonexistent",
            "worktree",
            "add",
            "--quiet",
            "--detach",
            "../linked",
            "HEAD",
        ],
    );
    let linked = env.root.path().join("linked");
    env.project = linked.join("nested [a]");
    fs::create_dir(&env.project).unwrap();
    let report = env.success(&["config", "set", "model", "linked-model"]);
    assert!(report.contains("info/exclude"), "{report}");
    assert!(
        fs::read_to_string(main.join(".git/info/exclude"))
            .unwrap()
            .ends_with("/nested\\ \\[a\\]/.kuru/config.local.toml\n")
    );
    git(
        &env.project,
        &["check-ignore", "--quiet", ".kuru/config.local.toml"],
    );
    assert!(!main.join(".kuru").exists());
    assert_eq!(effective(&env)["model"].as_str(), Some("linked-model"));
}
