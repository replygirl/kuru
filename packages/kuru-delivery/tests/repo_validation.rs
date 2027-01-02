#![cfg(test)]
#![cfg(feature = "tooling")]

use kuru_delivery::command::BlockingCommand as Command;
use std::{fs, path::PathBuf};
#[path = "support/files.rs"]
mod files;

use kuru_delivery::repo;

#[cfg(unix)]
use kuru_delivery::command;
#[cfg(unix)]
#[path = "support/fixture_git.rs"]
mod fixture_git;
#[cfg(unix)]
#[path = "support/launch_budget.rs"]
mod launch_budget;

/// The actual shared lint configuration, so fixtures start from what passes.
const ROOT_CLIPPY: &str = include_str!("../../../clippy.toml");

struct Repository(tempfile::TempDir);

impl Repository {
    fn new() -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.write("Cargo.toml", concat!(
            "[workspace]\nmembers = [\"apps/kuru-tui\", \"packages/kuru-core\"]\n",
            "[workspace.dependencies]\nserde = \"=1.0.229\"\nkuru-core = { path = \"packages/kuru-core\" }\n",
            "[workspace.lints.clippy]\n", include_str!("support/panic-lints.toml")
        ));
        repo.write("mise.toml", "monorepo_root = true\n[tools]\nrust = \"1.98.1\"\n[monorepo]\nconfig_roots = [\"apps/*\", \"packages/*\"]\n");
        repo.write("rust-toolchain.toml", "[toolchain]\nchannel = \"1.98.1\"\n");
        repo.write("AGENTS.md", "# Kuru\nCanonical instructions.\n");
        repo.write("CLAUDE.md", "@AGENTS.md\n");
        repo.write("clippy.toml", ROOT_CLIPPY);
        repo.write(
            "apps/kuru-tui/Cargo.toml",
            "[package]\nname = \"kuru\"\n[lints]\nworkspace = true\n[dependencies]\nserde.workspace = true\n",
        );
        repo.write(
            "apps/kuru-tui/mise.toml",
            "[tasks.test]\nrun = \"cargo test -p kuru\"\n",
        );
        repo.write(
            "packages/kuru-core/Cargo.toml",
            "[package]\nname = \"kuru-core\"\n[lints]\nworkspace = true\n",
        );
        repo.write(
            "packages/kuru-core/mise.toml",
            "[tasks.test]\nrun = \"cargo test -p kuru-core\"\n",
        );
        repo.write("apps/kuru-docs/package.json", "{\"private\":true}");
        repo.write(
            "apps/kuru-docs/mise.toml",
            "[tasks.build]\nrun = \"npm run docs:build\"\n",
        );
        repo
    }

    fn write(&self, relative: &str, content: &str) -> PathBuf {
        let path = self.0.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        path
    }

    fn errors(&self) -> Vec<String> {
        repo::check(self.0.path()).unwrap()
    }

    fn replace(&self, relative: &str, old: &str, new: &str) {
        let path = self.0.path().join(relative);
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.contains(old));
        fs::write(path, content.replace(old, new)).unwrap();
    }
}

#[test]
fn owned_packages_exact_pins_and_canonical_instructions_pass_real_cli() {
    let repo = Repository::new();
    repo.write(
        "scripts/install.sh",
        "#!/usr/bin/env bash\nexec cargo run --bin kuru-delivery -- \"$@\"\n",
    );
    repo.write(
        "scripts/check-commit.sh",
        "#!/usr/bin/env bash\nexec cog verify --file \"$1\"\n",
    );
    repo.write(
        "scripts/install.ps1",
        "& $PSScriptRoot/../packages/kuru-delivery/support/install.ps1 @args\n",
    );
    assert!(repo.errors().is_empty());
    let output = Command::new(env!("CARGO_BIN_EXE_kuru-delivery"))
        .args(["repo", "--root"])
        .arg(repo.0.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    repo.write("CLAUDE.md", "Duplicated instructions.");
    let output = Command::new(env!("CARGO_BIN_EXE_kuru-delivery"))
        .args(["repo", "--root"])
        .arg(repo.0.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("@AGENTS.md"));
}

#[test]
fn rust_toolchain_and_mise_monorepo_scope_must_match() {
    let repo = Repository::new();
    repo.replace("rust-toolchain.toml", "1.98.1", "1.97.0");
    assert!(
        repo.errors()
            .iter()
            .any(|error| error.contains("Rust pins differ"))
    );
    repo.write("mise.toml", "[tools]\nnode = \"26.8.2\"\n");
    let errors = repo.errors();
    assert!(errors.iter().any(|error| error.contains("monorepo_root")));
    assert!(errors.iter().any(|error| error.contains("apps/*")));
    assert!(errors.iter().any(|error| error.contains("packages/*")));
}

#[test]
fn root_rust_pin_may_carry_tool_options_but_must_match_the_toolchain() {
    let repo = Repository::new();
    let options = "rust = { version = \"1.98.1\", mr_boxington = \"{{ get_env(name='KURU_MBX', default='1') != '0' }}\" }\nmr-boxington = { version = \"1.17.0\", os = [\"linux\", \"macos/arm64\", \"windows\"] }";
    repo.replace("mise.toml", "rust = \"1.98.1\"", options);
    assert!(repo.errors().is_empty(), "{:?}", repo.errors());
    repo.replace("rust-toolchain.toml", "1.98.1", "1.97.0");
    assert!(
        repo.errors()
            .iter()
            .any(|error| error.contains("Rust pins differ"))
    );
    let repo = Repository::new();
    repo.replace(
        "mise.toml",
        "rust = \"1.98.1\"",
        "rust = { mr_boxington = true }",
    );
    let errors = repo.errors();
    assert!(
        errors
            .iter()
            .any(|error| error.contains("Rust pins differ"))
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("rust must be exactly pinned"))
    );
}

#[test]
fn root_mise_tools_require_exact_versions() {
    for pin in [
        "\"latest\"",
        "\"1.17\"",
        "\"^1.17.0\"",
        "{ version = \"latest\", os = [\"linux\"] }",
        "{ os = [\"linux\"] }",
        "[\"1.17.0\", \"1.18.0\"]",
    ] {
        let repo = Repository::new();
        repo.replace(
            "mise.toml",
            "rust = \"1.98.1\"\n",
            &format!("rust = \"1.98.1\"\nmr-boxington = {pin}\n"),
        );
        assert!(
            repo.errors()
                .iter()
                .any(|error| error.contains("mr-boxington must be exactly pinned")),
            "{pin}"
        );
    }
}

#[test]
fn registry_dependencies_require_complete_exact_versions() {
    for version in [
        "1.2.3",
        "^1.2.3",
        "=1.*",
        "=latest",
        "=1.2",
        "=1.2.3 || =2.0.0",
    ] {
        let repo = Repository::new();
        repo.replace("Cargo.toml", "=1.0.229", version);
        assert!(
            repo.errors()
                .iter()
                .any(|error| error.contains("serde must be exactly pinned")),
            "{version}"
        );
    }
    let repo = Repository::new();
    repo.replace("Cargo.toml", "=1.0.229", "=1.0.0-alpha.2");
    assert!(repo.errors().is_empty());
    repo.replace(
        "Cargo.toml",
        "serde = \"=1.0.0-alpha.2\"",
        "serde = { git = \"https://example.invalid/repo\" }",
    );
    assert!(
        repo.errors()
            .iter()
            .any(|error| error.contains("exact registry pin"))
    );
    assert!(
        repo.errors()
            .iter()
            .any(|error| error.contains("needs an exact version"))
    );
}

#[test]
fn workspace_members_and_paths_belong_directly_to_apps_or_packages() {
    for member in [
        "outside",
        "apps/../outside",
        "apps/nested/child",
        "apps/*",
        "/tmp/outside",
        "apps/./hidden",
        "packages/.hidden",
    ] {
        let repo = Repository::new();
        repo.replace("Cargo.toml", "apps/kuru-tui", member);
        assert!(
            repo.errors()
                .iter()
                .any(|error| error.contains("must belong directly")),
            "{member}"
        );
    }
    let repo = Repository::new();
    repo.replace(
        "Cargo.toml",
        "path = \"packages/kuru-core\"",
        "path = \"../external\"",
    );
    assert!(
        repo.errors()
            .iter()
            .any(|error| error.contains("path must belong"))
    );
}

#[test]
fn package_manifests_tasks_and_workspace_membership_cannot_go_missing() {
    let repo = Repository::new();
    fs::remove_file(repo.0.path().join("packages/kuru-core/Cargo.toml")).unwrap();
    fs::remove_file(repo.0.path().join("apps/kuru-tui/mise.toml")).unwrap();
    fs::remove_file(repo.0.path().join("apps/kuru-docs/mise.toml")).unwrap();
    repo.write(
        "packages/orphan/Cargo.toml",
        "[package]\nname = \"orphan\"\n",
    );
    let errors = repo.errors();
    assert!(
        errors
            .iter()
            .any(|error| error.contains("workspace member missing"))
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("apps/kuru-tui: package-owned mise.toml"))
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("apps/kuru-docs: package-owned mise.toml"))
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("missing from Cargo workspace: packages/orphan"))
    );
}

#[test]
fn member_dependencies_inherit_workspace_pins_including_target_sections() {
    let repo = Repository::new();
    repo.write("apps/kuru-tui/Cargo.toml", "[dependencies]\nserde = \"=1.0.229\"\n[target.'cfg(unix)'.dev-dependencies]\nserde_json = \"=1.0.151\"\n");
    let errors = repo.errors();
    assert!(
        errors
            .iter()
            .any(|error| error.contains("dependency serde must inherit"))
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("dependency serde_json must inherit"))
    );
}

#[test]
fn root_language_projects_scripts_and_unneeded_interpreters_are_rejected() {
    let repo = Repository::new();
    for filename in [
        "package.json",
        "package-lock.json",
        "bun.lock",
        "bun.lockb",
        "pyproject.toml",
        "uv.lock",
    ] {
        repo.write(filename, "fixture");
    }
    repo.write("scripts/legacy.py", "fixture");
    repo.write("scripts/unowned.ps1", "fixture");
    repo.replace(
        "mise.toml",
        "[tools]",
        "[tools]\nbun = \"1.4.2\"\npython = \"3.14.7\"\nuv = \"0.10.0\"",
    );
    let errors = repo.errors();
    assert_eq!(
        errors
            .iter()
            .filter(|error| error.contains("language tooling must belong"))
            .count(),
        6
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("helper implementation must belong"))
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("scripts/unowned.ps1"))
    );
    assert_eq!(
        errors
            .iter()
            .filter(|error| error.contains("not required by native"))
            .count(),
        3
    );
}

#[test]
fn canonical_instructions_and_malformed_metadata_fail_explicitly() {
    let repo = Repository::new();
    repo.write("AGENTS.md", "See another file.");
    assert!(
        repo.errors()
            .iter()
            .any(|error| error.contains("canonical repository instructions"))
    );
    repo.write("Cargo.toml", "invalid TOML {");
    assert!(
        repo::check(repo.0.path())
            .unwrap_err()
            .to_string()
            .contains("parse")
    );
    repo.write("Cargo.toml", "[package]\nname = \"wrong-root\"\n");
    assert!(
        repo::check(repo.0.path())
            .unwrap_err()
            .to_string()
            .contains("lacks workspace")
    );
}

#[cfg(unix)]
#[test]
fn member_symlink_does_not_read_an_external_manifest() {
    let repo = Repository::new();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("Cargo.toml"), "invalid external TOML {").unwrap();
    fs::remove_dir_all(repo.0.path().join("packages/kuru-core")).unwrap();
    files::symlink(outside.path(), repo.0.path().join("packages/kuru-core")).unwrap();
    assert!(
        repo.errors()
            .iter()
            .any(|error| error.contains("escapes repository"))
    );
}

#[test]
fn per_platform_tool_options_require_their_complete_lock_entry() {
    const PLATFORM_PIN: &str = "[tools.\"github:aligned-team/cospec\"]\nversion = \"0.7.1\"\n\n[tools.\"github:aligned-team/cospec\".platforms.windows-arm64]\nasset_pattern = \"cospec-*-windows-x64.zip\"\n";
    const HOST_ELEMENT: &str = "[[tools.\"github:aligned-team/cospec\"]]\nversion = \"0.7.1\"\nbackend = \"github:aligned-team/cospec\"\nspecifiers = [\"0.7.1\"]\n\n[tools.\"github:aligned-team/cospec\".\"platforms.windows-x64\"]\nchecksum = \"sha256:823a\"\nurl = \"https://example.invalid/cospec-0.7.1-windows-x64.zip\"\n";
    const OPTION_ELEMENT: &str = "\n[[tools.\"github:aligned-team/cospec\"]]\nversion = \"0.7.1\"\nbackend = \"github:aligned-team/cospec\"\nspecifiers = [\"0.7.1\"]\n\n[tools.\"github:aligned-team/cospec\".options]\nasset_pattern = \"cospec-*-windows-x64.zip\"\n\n[tools.\"github:aligned-team/cospec\".\"platforms.windows-arm64\"]\nchecksum = \"sha256:823a\"\nurl = \"https://example.invalid/cospec-0.7.1-windows-x64.zip\"\n";
    let lock_error = |repo: &Repository| {
        repo.errors()
            .iter()
            .any(|error| error.contains("windows-arm64 option entry"))
    };

    let repo = Repository::new();
    let config = format!(
        "{}{PLATFORM_PIN}",
        std::fs::read_to_string(repo.0.path().join("mise.toml")).unwrap()
    );
    repo.write("mise.toml", &config);
    repo.write(
        "mise.lock",
        &format!("lockfile_version = 1\n\n{HOST_ELEMENT}{OPTION_ELEMENT}"),
    );
    assert!(repo.errors().is_empty(), "{:?}", repo.errors());

    // An unlocked install on another host removes the whole option element.
    repo.write(
        "mise.lock",
        &format!("lockfile_version = 1\n\n{HOST_ELEMENT}"),
    );
    assert!(lock_error(&repo));

    // Auto-lock can re-add the platform row without the request binding.
    repo.write(
        "mise.lock",
        &format!("lockfile_version = 1\n\n{HOST_ELEMENT}{OPTION_ELEMENT}"),
    );
    repo.replace(
        "mise.lock",
        "specifiers = [\"0.7.1\"]\n\n[tools.\"github:aligned-team/cospec\".options]",
        "\n[tools.\"github:aligned-team/cospec\".options]",
    );
    assert!(lock_error(&repo));

    for (old, new) in [
        (
            "checksum = \"sha256:823a\"\nurl = \"https://example.invalid/cospec-0.7.1-windows-x64.zip\"\n",
            "url = \"https://example.invalid/cospec-0.7.1-windows-x64.zip\"\n",
        ),
        (
            "asset_pattern = \"cospec-*-windows-x64.zip\"\n\n[tools.\"github:aligned-team/cospec\".\"platforms.windows-arm64\"]",
            "asset_pattern = \"cospec-*-windows-arm64.zip\"\n\n[tools.\"github:aligned-team/cospec\".\"platforms.windows-arm64\"]",
        ),
    ] {
        repo.write(
            "mise.lock",
            &format!("lockfile_version = 1\n\n{HOST_ELEMENT}{OPTION_ELEMENT}"),
        );
        let content = std::fs::read_to_string(repo.0.path().join("mise.lock")).unwrap();
        let at = content.rfind(old).unwrap();
        repo.write(
            "mise.lock",
            &format!("{}{new}{}", &content[..at], &content[at + old.len()..]),
        );
        assert!(lock_error(&repo));
    }

    std::fs::remove_file(repo.0.path().join("mise.lock")).unwrap();
    assert!(
        repo::check(repo.0.path())
            .unwrap_err()
            .to_string()
            .contains("mise.lock")
    );

    repo.replace("mise.toml", "[tools.\"github:aligned-team/cospec\".platforms.windows-arm64]\nasset_pattern = \"cospec-*-windows-x64.zip\"\n", "[tools.\"github:aligned-team/cospec\".platforms]\nwindows-arm64 = \"cospec-*-windows-x64.zip\"\n");
    repo.write(
        "mise.lock",
        &format!("lockfile_version = 1\n\n{HOST_ELEMENT}{OPTION_ELEMENT}"),
    );
    assert!(
        repo.errors()
            .iter()
            .any(|error| error.contains("options must be a table"))
    );
}

const WORKFLOWS: &[&str] = &[
    "bundle-build.yml",
    "ci.yml",
    "harness-evaluations.yml",
    "native-tests.yml",
    "permission-evaluations.yml",
    "pr-title.yml",
    "pull-request.yml",
    "quality.yml",
    "release.yml",
];

/// The fixed apt step text in native-tests.yml and pull-request.yml: each fetch is
/// bounded and the update and install pair runs at most twice.
const FIXED_APT: &str = r#"          # These packages come from the Ubuntu archive. apt reads only its deb822
          # list and no other sources.list.d entry, so an outage of a third-party
          # repository on the runner image cannot fail this step; errors from the
          # archive still fail it.
          if [ ! -f /etc/apt/sources.list.d/ubuntu.sources ]; then
            echo 'The runner image has no Ubuntu archive list at /etc/apt/sources.list.d/ubuntu.sources' >&2
            exit 1
          fi
          # Runner mirror-list entries can route package indexes through a slow
          # HTTP Azure mirror. Pin only that deb822 URI to the official HTTPS
          # archive, preserving the signed suites and components.
          ubuntu_source=/etc/apt/sources.list.d/ubuntu.sources
          if grep -Fxq 'URIs: mirror+file:/etc/apt/apt-mirrors.txt' "$ubuntu_source"; then
            sudo sed -i 's#^URIs: mirror+file:/etc/apt/apt-mirrors\.txt$#URIs: https://archive.ubuntu.com/ubuntu#' "$ubuntu_source"
          elif ! grep -Eq '^URIs: https://archive\.ubuntu\.com/ubuntu/?$' "$ubuntu_source"; then
            echo 'The Ubuntu archive list has no recognized mirror-list or official HTTPS archive URI' >&2
            exit 1
          fi
          # Job 110454097537 stalled 42 minutes inside apt-get update, past apt's
          # own bounds, so coreutils timeout caps each fetch. The cap lets apt's
          # bounds end a failure first, with apt's own error; derivation in the
          # Measured basis of openspec change bound-apt-fixture-tools-step:
          #   127 s  one stalled item under apt 2.8.3 defaults: (1 + 3 retries)
          #          x 30 s per wait + 1 + 2 + 4 s retry delays (basehttp.cc
          #          TimeOut(30), acquire-item.cc Acquire::Retries 3,
          #          acquire-worker.cc Acquire::Retries::Delay)
          #  + 17 s  that hang's mirror fallback, mirror list to first Hit:
          #  + 43 s  slowest whole step over 200 healthy partition jobs
          #  = 187 s for each fetch
          budget=187
          # The update and install pair runs at most twice; nothing else retries.
          for attempt in 1 2; do
            echo "Ubuntu archive apt attempt $attempt of 2"
            status=0
            timeout "$budget" sudo apt-get -o Dir::Etc::sourcelist=/etc/apt/sources.list.d/ubuntu.sources -o Dir::Etc::sourceparts=/dev/null update || status=$?
            if [ "$status" -eq 0 ]; then
              timeout "$budget" sudo apt-get -o Dir::Etc::sourcelist=/etc/apt/sources.list.d/ubuntu.sources -o Dir::Etc::sourceparts=/dev/null \
                install -y --no-install-recommends dbus gnome-keyring libsecret-tools || status=$?
            fi
            if [ "$status" -eq 0 ]; then
              exit 0
            elif [ "$attempt" -eq 1 ]; then
              echo "::warning::Ubuntu archive apt attempt 1 of 2 failed with exit status $status (124 = timed out after $budget s), retrying once"
            fi
          done
          echo "::error::Ubuntu archive apt attempt 2 of 2 failed with exit status $status (124 = timed out after $budget s)"
          exit "$status"
"#;
/// The same step before the fix, as run 36453397286 partition 7 ran it.
const INCIDENT_APT: &str = "          sudo apt-get update
          sudo apt-get install -y --no-install-recommends dbus gnome-keyring libsecret-tools
";
const FIXED_EXEC: &str =
    "  # Jobs install only their mise-action install_args. Windows exe shims run
  # `mise x`, which would otherwise download every other configured tool.
  MISE_EXEC_AUTO_INSTALL: \"false\"
";
const PARTITION_OFFLINE: &str =
    "      # Import the run's verified bundle inputs; never download them here.
      KURU_DOLT_BUNDLE_OFFLINE: \"true\"
";

impl Repository {
    /// A repository carrying this checkout's actual workflows.
    fn with_workflows() -> Self {
        let repo = Self::new();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
        for &name in WORKFLOWS {
            let text = fs::read_to_string(source.join(name)).unwrap();
            repo.write(&format!(".github/workflows/{name}"), &text);
        }
        repo
    }

    fn workflow_errors(&self) -> Vec<String> {
        self.errors()
            .into_iter()
            .filter(|error| error.starts_with(".github/workflows/"))
            .collect()
    }
}

#[test]
fn actual_workflows_fetch_only_what_each_job_uses() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let mut present: Vec<_> = fs::read_dir(&source)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    present.sort();
    assert_eq!(present, WORKFLOWS, "a new workflow must join this check");
    let repo = Repository::with_workflows();
    assert!(repo.errors().is_empty(), "{:?}", repo.errors());
}

#[test]
fn incident_exec_auto_install_workflow_is_rejected() {
    // Run 36319170835: without the workflow-level opt-out, a Windows shim's
    // `mise x` downloaded five unselected tools and mr-boxington returned 500.
    let repo = Repository::with_workflows();
    repo.replace(".github/workflows/native-tests.yml", FIXED_EXEC, "");
    assert_eq!(
        repo.workflow_errors(),
        [
            ".github/workflows/native-tests.yml: uses mise, so its workflow-level env must set MISE_EXEC_AUTO_INSTALL: \"false\""
        ]
    );
    // An explicit "true" or an override below the workflow brings it back.
    let repo = Repository::with_workflows();
    repo.replace(
        ".github/workflows/quality.yml",
        "MISE_EXEC_AUTO_INSTALL: \"false\"",
        "MISE_EXEC_AUTO_INSTALL: \"true\"",
    );
    repo.replace(
        ".github/workflows/native-tests.yml",
        "      KURU_NATIVE_MODE:",
        "      MISE_EXEC_AUTO_INSTALL: \"true\"\n      KURU_NATIVE_MODE:",
    );
    repo.replace(
        ".github/workflows/native-tests.yml",
        "        env:\n          GITHUB_TOKEN: ${{ github.token }}\n      # Provisioning, not hiding:",
        "        env:\n          GITHUB_TOKEN: ${{ github.token }}\n          MISE_EXEC_AUTO_INSTALL: \"true\"\n        name: Override selected tools\n      # Provisioning, not hiding:",
    );
    repo.replace(
        ".github/workflows/ci.yml",
        "      - name: Prepare each pinned upstream archive once",
        "      - name: Override tools in script\n        run: echo 'MISE_EXEC_AUTO_INSTALL=true' >> \"$GITHUB_ENV\"\n      - name: Prepare each pinned upstream archive once",
    );
    assert_eq!(
        repo.workflow_errors(),
        [
            ".github/workflows/ci.yml: job bundle-inputs step Override tools in script overrides MISE_EXEC_AUTO_INSTALL in its script; set it only in the workflow-level env",
            ".github/workflows/native-tests.yml: job shard overrides MISE_EXEC_AUTO_INSTALL; set it only in the workflow-level env",
            ".github/workflows/native-tests.yml: job shard step Override selected tools overrides MISE_EXEC_AUTO_INSTALL; set it only in the workflow-level env",
            ".github/workflows/quality.yml: uses mise, so its workflow-level env must set MISE_EXEC_AUTO_INSTALL: \"false\"",
        ]
    );
}

#[test]
fn mise_steps_must_name_the_tools_they_install() {
    let repo = Repository::new();
    let workflow = "name: Fixture\non: push\nenv:\n  MISE_EXEC_AUTO_INSTALL: false\n  MISE_TASK_RUN_AUTO_INSTALL: false\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: jdx/mise-action@bc30249b41c81d3b2b854c6d75811b645312ae9f # v5.9.1\n        with:\n          install_args: rust\n      - name: Selected tools\n        run: |\n          mise install --locked rust aqua:rhysd/actionlint\n          MISE_LOCKED=1 mise i cargo:cargo-audit\n";
    repo.write(".github/workflows/fixture.yaml", workflow);
    repo.write(".github/workflows/notes.md", "mise install");
    assert!(repo.errors().is_empty(), "{:?}", repo.errors());
    repo.replace(
        ".github/workflows/fixture.yaml",
        "        with:\n          install_args: rust\n",
        "        with:\n          install_args: \" \"\n      - uses: jdx/mise-action@bc30249b41c81d3b2b854c6d75811b645312ae9f # v5.9.1\n",
    );
    repo.replace(
        ".github/workflows/fixture.yaml",
        "          MISE_LOCKED=1 mise i cargo:cargo-audit\n",
        "          MISE_LOCKED=1 mise i\n          sudo env mise install --locked # every configured tool\n          echo ready && mise.exe install --yes\n",
    );
    assert_eq!(
        repo.workflow_errors(),
        [
            ".github/workflows/fixture.yaml: job build step Selected tools runs `mise install` without naming the tools to install",
            ".github/workflows/fixture.yaml: job build step jdx/mise-action@bc30249b41c81d3b2b854c6d75811b645312ae9f uses jdx/mise-action without explicit install_args naming the tools the job uses",
        ]
    );
    // A workflow that never runs mise needs no opt-out.
    let repo = Repository::new();
    repo.write(
        ".github/workflows/plain.yml",
        "on: push\njobs:\n  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo mise is not called here\n",
    );
    assert!(repo.errors().is_empty(), "{:?}", repo.errors());
    repo.write(
        ".github/workflows/plain.yml",
        "on: push\njobs:\n  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - run: mise run lint\n",
    );
    assert_eq!(
        repo.workflow_errors(),
        [
            ".github/workflows/plain.yml: uses mise, so its workflow-level env must set MISE_EXEC_AUTO_INSTALL: \"false\"",
            ".github/workflows/plain.yml: uses mise, so its workflow-level env must set MISE_TASK_RUN_AUTO_INSTALL: \"false\"",
        ]
    );
    // Options, their values and prefixes do not hide a bare install. The
    // value options are mise 2027.1.1's global `-C/--cd`, `-E/--env` and
    // `-j/--jobs`, and install's `-j/--jobs`, `--minimum-release-age` and
    // `--shared`.
    let script = |command: &str| {
        format!(
            "on: push\nenv:\n  MISE_EXEC_AUTO_INSTALL: \"false\"\n  MISE_TASK_RUN_AUTO_INSTALL: \"false\"\njobs:\n  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - run: {command}\n"
        )
    };
    for bare in [
        "sudo -E mise install",
        "mise install --jobs 4",
        "mise install --env ci",
        "mise install --shared /opt/mise",
        "mise -y install",
        "mise --cd . install",
        "mise install -j 4",
        "mise install --minimum-release-age 90d",
        "mise -C . -E ci -yj 4 install --locked",
        "/home/runner/.local/bin/mise i --",
        // A prefix's option value or timeout's duration is not the program.
        "timeout 600 mise install",
        "timeout -k 5 -s KILL 600 mise install",
        "sudo -u runner mise install",
        "sudo -Eu runner env -u MISE_ENV nice -n 5 nohup mise install",
        "exec -a mise-install mise install",
        "env -S 'mise install'",
    ] {
        repo.write(".github/workflows/plain.yml", &script(bare));
        assert_eq!(
            repo.workflow_errors(),
            [
                ".github/workflows/plain.yml: job lint step step 1 runs `mise install` without naming the tools to install"
            ],
            "{bare}"
        );
    }
    for named in [
        "mise install --jobs 4 rust",
        "mise --cd . install --shared /opt/mise rust",
        "mise install --jobs=4 rust",
        "mise -j4 install rust",
        "mise install -- rust",
        "mise run install",
        "sudo -u runner mise install rust",
        "timeout -k 5 600 mise install rust",
        "mise upgrade rust",
        "mise bootstrap packages apply --yes",
    ] {
        repo.write(".github/workflows/plain.yml", &script(named));
        assert!(repo.errors().is_empty(), "{named}: {:?}", repo.errors());
    }
    // `upgrade` and `bootstrap` also install every configured tool when
    // given none (mise 2027.1.1 `docs/cli/upgrade.md`, `docs/cli/bootstrap.md`:
    // phase 7, versioned tools).
    for (bare, subcommand) in [
        ("mise upgrade", "upgrade"),
        ("mise up -x go --minimum-release-age 90d", "upgrade"),
        ("mise upgrade --pr --group ci", "upgrade"),
        (
            "mise upgrade --pr --pr-branch tools --pr-base main --pr-verify check --pr-title update",
            "upgrade",
        ),
        ("mise upgrade --pr --pr-rebase 42", "upgrade"),
        ("mise bootstrap", "bootstrap"),
        (
            "mise bootstrap --from example/repo --config-dir config",
            "bootstrap",
        ),
        (
            "mise bootstrap --adopt example/repo --keep-local file",
            "bootstrap",
        ),
        ("mise bs --yes --only tools", "bootstrap"),
        (
            "timeout 900 mise bootstrap --from-dir /tmp/x -y",
            "bootstrap",
        ),
    ] {
        repo.write(".github/workflows/plain.yml", &script(bare));
        assert_eq!(
            repo.workflow_errors(),
            [format!(
                ".github/workflows/plain.yml: job lint step step 1 runs `mise {subcommand}` without naming the tools to install"
            )],
            "{bare}"
        );
    }
    // mise-action runs `mise install <install_args>`: options alone are the
    // same bare install.
    let action = |arguments: &str| {
        format!(
            "on: push\nenv:\n  MISE_EXEC_AUTO_INSTALL: \"false\"\n  MISE_TASK_RUN_AUTO_INSTALL: \"false\"\njobs:\n  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: jdx/mise-action@bc30249b41c81d3b2b854c6d75811b645312ae9f # v5.9.1\n        with:\n          install_args: {arguments}\n"
        )
    };
    for bare in [
        "--jobs 4",
        "-y",
        "--shared /opt/x",
        "-j 4 --locked --",
        "\"\"",
    ] {
        repo.write(".github/workflows/plain.yml", &action(bare));
        assert_eq!(
            repo.workflow_errors(),
            [
                ".github/workflows/plain.yml: job lint step jdx/mise-action@bc30249b41c81d3b2b854c6d75811b645312ae9f uses jdx/mise-action without explicit install_args naming the tools the job uses"
            ],
            "{bare}"
        );
    }
    for named in ["--jobs 4 rust", "-- rust", "rust aqua:jdx/hk"] {
        repo.write(".github/workflows/plain.yml", &action(named));
        assert!(repo.errors().is_empty(), "{named}: {:?}", repo.errors());
    }
    repo.write(".github/workflows/plain.yml", "jobs: [unterminated");
    assert!(
        repo::check(repo.0.path())
            .unwrap_err()
            .to_string()
            .contains("parse .github/workflows/plain.yml")
    );
}

#[test]
fn incident_apt_update_over_every_source_is_rejected() {
    // Run 36453397286, Ubuntu coverage partition 7: `apt-get update` failed
    // on packages.microsoft.com (403), a runner-image list the step never used.
    let repo = Repository::with_workflows();
    for name in ["native-tests.yml", "pull-request.yml"] {
        repo.replace(
            &format!(".github/workflows/{name}"),
            FIXED_APT,
            INCIDENT_APT,
        );
    }
    let errors = repo.workflow_errors();
    let expected: Vec<String> = [
        ("native-tests.yml", "shard"),
        ("pull-request.yml", "checks"),
    ]
    .iter()
    .flat_map(|(name, job)| {
        [
            "apt-get install -y --no-install-recommends dbus gnome-keyring libsecret-tools",
            "apt-get update",
        ]
        .map(|command| format!(".github/workflows/{name}: job {job} step Install Ubuntu native secret-store fixture tools runs `{command}` over every configured apt source; name the needed list with one -o Dir::Etc::sourcelist=/..., make the last -o Dir::Etc::sourceparts=/dev/null, and pass no -c"))
    })
    .collect();
    assert_eq!(errors, expected);
    // The bounded retry loop hides neither fetch in either workflow: each
    // begins its own command after only the `timeout "$budget" sudo` prefix,
    // so reading the parts directory again in one of them is still rejected.
    let list = "-o Dir::Etc::sourcelist=/etc/apt/sources.list.d/ubuntu.sources";
    let parts = " -o Dir::Etc::sourceparts=/dev/null";
    let fetches = [
        (
            format!(
                "            timeout \"$budget\" sudo apt-get {list}{parts} update || status=$?\n"
            ),
            format!("apt-get {list} update"),
        ),
        (
            format!("              timeout \"$budget\" sudo apt-get {list}{parts} \\\n"),
            format!(
                "apt-get {list} install -y --no-install-recommends dbus gnome-keyring libsecret-tools"
            ),
        ),
    ];
    for (name, job) in [
        ("native-tests.yml", "shard"),
        ("pull-request.yml", "checks"),
    ] {
        for (line, command) in &fetches {
            let repo = Repository::with_workflows();
            repo.replace(
                &format!(".github/workflows/{name}"),
                line,
                &line.replacen(parts, "", 1),
            );
            assert_eq!(
                repo.workflow_errors(),
                [format!(
                    ".github/workflows/{name}: job {job} step Install Ubuntu native secret-store fixture tools runs `{command}` over every configured apt source; name the needed list with one -o Dir::Etc::sourcelist=/..., make the last -o Dir::Etc::sourceparts=/dev/null, and pass no -c"
                )]
            );
        }
    }
    // Naming a list is not enough while the parts directory is still read,
    // and the `apt` front end fetches the same way.
    let repo = Repository::with_workflows();
    repo.replace(
        ".github/workflows/pull-request.yml",
        FIXED_APT,
        "          sudo apt -o Dir::Etc::sourcelist=/etc/apt/sources.list.d/ubuntu.sources update; sudo apt-get -oDir::Etc::sourcelist=/etc/apt/sources.list.d/ubuntu.sources -oDir::Etc::sourceparts=/dev/null install -y dbus\n          sudo -E DEBIAN_FRONTEND=noninteractive apt-get upgrade\n",
    );
    let unrestricted = |command: &str| {
        format!(
            ".github/workflows/pull-request.yml: job checks step Install Ubuntu native secret-store fixture tools runs `{command}` over every configured apt source; name the needed list with one -o Dir::Etc::sourcelist=/..., make the last -o Dir::Etc::sourceparts=/dev/null, and pass no -c"
        )
    };
    assert_eq!(
        repo.workflow_errors(),
        [
            unrestricted(
                "apt -o Dir::Etc::sourcelist=/etc/apt/sources.list.d/ubuntu.sources update"
            ),
            unrestricted("apt-get upgrade"),
        ]
    );
    // A shell's -c string and add-apt-repository, which updates every
    // source unless told not to (add-apt-repository(1) on noble: `-n,
    // --no-update`), are read as the fetches they run.
    let repo = Repository::with_workflows();
    repo.replace(
        ".github/workflows/pull-request.yml",
        FIXED_APT,
        "          sudo sh -c 'apt-get update'\n          bash --noprofile -ec \"apt-get -y upgrade\"\n          bash -o pipefail -c 'apt-get dist-upgrade'\n          sudo add-apt-repository -y universe\n          sudo add-apt-repository -yn universe\n          sudo apt-add-repository --no-update ppa:example/tools\n",
    );
    assert_eq!(
        repo.workflow_errors(),
        [
            ".github/workflows/pull-request.yml: job checks step Install Ubuntu native secret-store fixture tools runs `add-apt-repository -y universe`, which refreshes every configured apt source; pass -n (--no-update) and update only the needed list".to_owned(),
            unrestricted("apt-get -y upgrade"),
            unrestricted("apt-get dist-upgrade"),
            unrestricted("apt-get update"),
        ]
    );
    // Prefix values and durations do not hide apt. apt applies settings in
    // order, so a later parts directory, a second list or a configuration
    // file can restore every source (apt-get(8), apt.conf(5)); its keys
    // ignore case.
    let repo = Repository::with_workflows();
    let restricted = "-o Dir::Etc::sourcelist=/etc/apt/sources.list.d/ubuntu.sources -o Dir::Etc::sourceparts=/dev/null";
    repo.replace(
        ".github/workflows/pull-request.yml",
        FIXED_APT,
        &format!(
            "          sudo -u root apt-get update\n          timeout 300 sudo apt-get -q update\n          sudo apt-get {restricted} -o Dir::Etc::sourceparts=/etc/apt/sources.list.d update\n          sudo apt-get {restricted} -o Dir::Etc::sourcelist=/etc/apt/sources.list install -y dbus\n          sudo apt-get -c /tmp/apt.conf {restricted} upgrade\n          sudo apt-get -o dir::etc::SOURCELIST=/etc/apt/sources.list.d/ubuntu.sources --option=DIR::ETC::SOURCEPARTS=/dev/null -yo Dir::Etc::sourceparts=/dev/null update\n"
        ),
    );
    assert_eq!(
        repo.workflow_errors(),
        [
            unrestricted(&format!("apt-get -c /tmp/apt.conf {restricted} upgrade")),
            unrestricted(&format!(
                "apt-get {restricted} -o Dir::Etc::sourcelist=/etc/apt/sources.list install -y dbus"
            )),
            unrestricted(&format!(
                "apt-get {restricted} -o Dir::Etc::sourceparts=/etc/apt/sources.list.d update"
            )),
            unrestricted("apt-get -q update"),
            unrestricted("apt-get update"),
        ]
    );
    // APT_CONFIG names a configuration file apt reads, at any level.
    let repo = Repository::with_workflows();
    repo.replace(
        ".github/workflows/pull-request.yml",
        FIXED_APT,
        &format!("          APT_CONFIG=/tmp/apt.conf sudo -E apt-get {restricted} update\n"),
    );
    repo.replace(
        ".github/workflows/native-tests.yml",
        FIXED_EXEC,
        &format!("{FIXED_EXEC}  APT_CONFIG: /tmp/apt.conf\n"),
    );
    assert_eq!(
        repo.workflow_errors(),
        [
            ".github/workflows/native-tests.yml: sets APT_CONFIG at workflow level; apt must read only the lists each fetch names",
            ".github/workflows/pull-request.yml: job checks step Install Ubuntu native secret-store fixture tools sets APT_CONFIG; apt must read only the lists each fetch names",
        ]
    );
}

#[test]
fn incident_partition_download_is_rejected() {
    // Run 36453397286, Windows on Arm behavior partition 2: every partition
    // downloaded the Dolt Windows x64 archive itself, and one got HTTP 500.
    let repo = Repository::with_workflows();
    repo.replace(".github/workflows/native-tests.yml", PARTITION_OFFLINE, "");
    repo.replace(".github/workflows/ci.yml", PARTITION_OFFLINE, "");
    let offline = "must run with KURU_DOLT_BUNDLE_OFFLINE: \"true\" from its job env, or the workflow env without a job override, and import the bundle inputs an earlier job of the run verified";
    assert_eq!(
        repo.workflow_errors(),
        [
            format!(".github/workflows/ci.yml: partition job native-memory {offline}"),
            format!(".github/workflows/native-tests.yml: partition job shard {offline}"),
        ]
    );
    // A step cannot reopen the network for bundle preparation.
    let repo = Repository::with_workflows();
    repo.replace(
        ".github/workflows/native-tests.yml",
        "          KURU_COVERAGE_PACKAGES: kuru,",
        "          KURU_DOLT_BUNDLE_OFFLINE: \"false\"\n          KURU_COVERAGE_PACKAGES: kuru,",
    );
    repo.replace(
        ".github/workflows/ci.yml",
        "          cd -- \"$GITHUB_WORKSPACE\"\n",
        "          cd -- \"$GITHUB_WORKSPACE\"\n          unset KURU_DOLT_BUNDLE_OFFLINE\n",
    );
    assert_eq!(
        repo.workflow_errors(),
        [
            ".github/workflows/ci.yml: job native-memory step Import the run's verified bundle inputs overrides the partition's KURU_DOLT_BUNDLE_OFFLINE in its script",
            ".github/workflows/native-tests.yml: job shard step Run one checked uninstrumented Windows on Arm partition overrides the partition's KURU_DOLT_BUNDLE_OFFLINE",
        ]
    );
    // Renaming the axis does not hide a job that runs a partition task.
    let repo = Repository::with_workflows();
    repo.replace(".github/workflows/native-tests.yml", PARTITION_OFFLINE, "");
    repo.replace(
        ".github/workflows/native-tests.yml",
        "        partition: [",
        "        part: [",
    );
    assert_eq!(
        repo.workflow_errors(),
        [format!(
            ".github/workflows/native-tests.yml: partition job shard {offline}"
        )]
    );
    // The workflow env may supply the setting; a job override may not undo it.
    let repo = Repository::new();
    let fan_out = |job_env: &str| {
        format!(
            "on: push\nenv:\n  MISE_EXEC_AUTO_INSTALL: \"false\"\n  MISE_TASK_RUN_AUTO_INSTALL: \"false\"\n  KURU_DOLT_BUNDLE_OFFLINE: \"true\"\njobs:\n  legs:\n    strategy:\n      matrix:\n        leg: [1, 2]\n    runs-on: ubuntu-latest{job_env}\n    steps:\n      - run: mise run //packages/kuru-delivery:test:partition\n"
        )
    };
    repo.write(".github/workflows/legs.yml", &fan_out(""));
    assert!(repo.errors().is_empty(), "{:?}", repo.errors());
    repo.write(
        ".github/workflows/legs.yml",
        &fan_out("\n    env:\n      KURU_DOLT_BUNDLE_OFFLINE: \"false\""),
    );
    assert_eq!(
        repo.workflow_errors(),
        [format!(
            ".github/workflows/legs.yml: partition job legs {offline}"
        )]
    );
    // A matrix without partitions is not a fan-out of the same inputs.
    let repo = Repository::new();
    repo.write(
        ".github/workflows/matrix.yml",
        "on: push\njobs:\n  build:\n    strategy:\n      matrix:\n        target: [a, b]\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo build\n  shard:\n    strategy:\n      matrix:\n        partition: [1, 2]\n    env:\n      KURU_DOLT_BUNDLE_OFFLINE: true\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo test\n",
    );
    assert!(repo.errors().is_empty(), "{:?}", repo.errors());
}

#[test]
fn every_partition_task_fan_out_must_be_offline() {
    // The check names the package's partition tasks; each task that runs
    // `coverage shard` must be recognized under any axis name.
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("mise.toml");
    let manifest: toml::Value = toml::from_str(&fs::read_to_string(manifest).unwrap()).unwrap();
    let mut tasks: Vec<&str> = manifest["tasks"]
        .as_table()
        .unwrap()
        .iter()
        .filter(|(_, task)| {
            task.get("run")
                .and_then(toml::Value::as_str)
                .is_some_and(|run| run.contains("-- coverage shard"))
        })
        .map(|(name, _)| name.as_str())
        .collect();
    tasks.sort_unstable();
    assert_eq!(tasks, ["coverage:shard", "test:partition"]);
    let repo = Repository::new();
    for task in tasks {
        repo.write(
            ".github/workflows/legs.yml",
            &format!(
                "on: push\nenv:\n  MISE_EXEC_AUTO_INSTALL: \"false\"\n  MISE_TASK_RUN_AUTO_INSTALL: \"false\"\njobs:\n  legs:\n    strategy:\n      matrix:\n        slice: [1, 2]\n    runs-on: ubuntu-latest\n    steps:\n      - run: mise run //packages/kuru-delivery:{task}\n"
            ),
        );
        assert_eq!(
            repo.workflow_errors(),
            [
                ".github/workflows/legs.yml: partition job legs must run with KURU_DOLT_BUNDLE_OFFLINE: \"true\" from its job env, or the workflow env without a job override, and import the bundle inputs an earlier job of the run verified"
            ],
            "{task}"
        );
    }
}

const FIXED_TASK: &str = "  MISE_TASK_RUN_AUTO_INSTALL: \"false\"\n";

#[test]
fn task_auto_install_is_off_at_workflow_level_only() {
    // `mise run` installs every missing configured tool before a task unless
    // MISE_TASK_RUN_AUTO_INSTALL is false, the same download as run
    // 36319170835's `mise x`.
    let repo = Repository::with_workflows();
    repo.replace(".github/workflows/native-tests.yml", FIXED_TASK, "");
    assert_eq!(
        repo.workflow_errors(),
        [
            ".github/workflows/native-tests.yml: uses mise, so its workflow-level env must set MISE_TASK_RUN_AUTO_INSTALL: \"false\""
        ]
    );
    let repo = Repository::with_workflows();
    repo.replace(
        ".github/workflows/ci.yml",
        "      MISE_LOCKED: \"1\"\n      MISE_NO_HOOKS: \"1\"\n      CARGO_INCREMENTAL: \"0\"\n      # Import",
        "      MISE_LOCKED: \"1\"\n      MISE_TASK_RUN_AUTO_INSTALL: \"false\"\n      MISE_NO_HOOKS: \"1\"\n      CARGO_INCREMENTAL: \"0\"\n      # Import",
    );
    repo.replace(
        ".github/workflows/quality.yml",
        "      - run: mise run docs:check\n",
        "      - run: mise run docs:check\n        env:\n          MISE_TASK_RUN_AUTO_INSTALL: \"true\"\n      - run: export MISE_TASK_RUN_AUTO_INSTALL=true\n",
    );
    assert_eq!(
        repo.workflow_errors(),
        [
            ".github/workflows/ci.yml: job native-memory overrides MISE_TASK_RUN_AUTO_INSTALL; set it only in the workflow-level env",
            ".github/workflows/quality.yml: job docs step step 5 overrides MISE_TASK_RUN_AUTO_INSTALL; set it only in the workflow-level env",
            ".github/workflows/quality.yml: job docs step step 6 overrides MISE_TASK_RUN_AUTO_INSTALL in its script; set it only in the workflow-level env",
        ]
    );
}

#[test]
fn release_workflow_has_no_task_auto_install_exemption() {
    // release.yml is held to the same rule as every other workflow: its
    // notes and build-docs jobs, once exempted, name their tool installs.
    let task_off = "  MISE_TASK_RUN_AUTO_INSTALL: \"false\"\n\nconcurrency";
    let workflow_level = ".github/workflows/release.yml: uses mise, so its workflow-level env must set MISE_TASK_RUN_AUTO_INSTALL: \"false\"";
    let job_level = |job: &str| {
        format!(
            ".github/workflows/release.yml: job {job} overrides MISE_TASK_RUN_AUTO_INSTALL; set it only in the workflow-level env"
        )
    };
    let repo = Repository::with_workflows();
    repo.replace(".github/workflows/release.yml", task_off, "\nconcurrency");
    assert_eq!(repo.workflow_errors(), [workflow_level]);
    // The exemption's arrangement, every other job opting out in its own env
    // while notes and build-docs leave task auto-install on, is rejected.
    repo.replace(
        ".github/workflows/release.yml",
        "    needs: plan\n    runs-on: ubuntu-latest\n",
        "    needs: plan\n    runs-on: ubuntu-latest\n    env:\n      MISE_TASK_RUN_AUTO_INSTALL: \"false\"\n",
    );
    assert_eq!(
        repo.workflow_errors(),
        [job_level("bump"), workflow_level.to_owned()]
    );
    // Neither formerly exempted job may set it for itself, even to "false",
    // nor may one of its steps.
    let repo = Repository::with_workflows();
    repo.replace(
        ".github/workflows/release.yml",
        "    needs: [plan, bump]\n    runs-on: ubuntu-latest\n    steps:\n",
        "    needs: [plan, bump]\n    runs-on: ubuntu-latest\n    env:\n      MISE_TASK_RUN_AUTO_INSTALL: \"false\"\n    steps:\n",
    );
    repo.replace(
        ".github/workflows/release.yml",
        "      contents: read\n      pages: read\n    steps:\n",
        "      contents: read\n      pages: read\n    env:\n      MISE_TASK_RUN_AUTO_INSTALL: \"true\"\n    steps:\n",
    );
    repo.replace(
        ".github/workflows/release.yml",
        "      - run: mise run //apps/kuru-docs:setup\n",
        "      - run: mise run //apps/kuru-docs:setup\n        env:\n          MISE_TASK_RUN_AUTO_INSTALL: \"true\"\n",
    );
    assert_eq!(
        repo.workflow_errors(),
        [
            job_level("build-docs"),
            ".github/workflows/release.yml: job build-docs step step 4 overrides MISE_TASK_RUN_AUTO_INSTALL; set it only in the workflow-level env".to_owned(),
            job_level("notes"),
        ]
    );
    // Their bare installs are rejected like any other job's.
    let repo = Repository::with_workflows();
    repo.replace(
        ".github/workflows/release.yml",
        "        run: mise run //packages/kuru-delivery:setup:test-tools\n      - name: Generate notes",
        "        run: mise install --include-task-tools\n      - name: Generate notes",
    );
    assert_eq!(
        repo.workflow_errors(),
        [
            ".github/workflows/release.yml: job notes step Install package-owned release tools runs `mise install` without naming the tools to install"
        ]
    );
}

impl Repository {
    fn lint_errors(&self) -> Vec<String> {
        self.errors()
            .into_iter()
            .filter(|error| !error.starts_with(".github/workflows/"))
            .collect()
    }
}

#[test]
fn actual_lint_configuration_is_the_only_one_and_is_never_switched_off() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let errors: Vec<String> = repo::check(&root)
        .unwrap()
        .into_iter()
        .filter(|error| {
            error.contains("clippy")
                || error.contains("disallowed")
                || error.contains("blocking call")
        })
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn async_source_checks_cover_native_targets_and_keep_reviews_local() {
    let repo = Repository::new();
    repo.write(
        "apps/kuru-tui/src/main.rs",
        r#"
        use std::{thread, fs::File as Local};
        use kuru_platform::fs::Directory as Checked;
        // blocking-review: a function-wide allowance is invalid
        async fn work(path: &str) {
            // blocking-review: checked on this statement only
            disk::read(path); disk::write(path, "");
            // blocking-review:
            Local::open(path);
            // blocking-review: cannot cover the body
            if condition { root.revalidate()?; }
            ensure!(matches!(disk::symlink_metadata(path), Ok(_)), "failed");
            tokio::task::spawn_blocking(move || disk::read(path)).await;
            tokio::task::spawn_blocking(move || async { disk::read_link(path)?; }).await;
            std::thread::spawn(move || thread::sleep(delay));
            std::thread::Builder::new().name(name).spawn(move || disk::write(path, bytes));
            files.run_blocking(move || root.revalidate()).await?;
            metadata_worker(cancel, move || directory.revalidate()).await?;
            #[cfg(test)] { disk::write(path, ""); }
            #[cfg(test)] ensure!(disk::read(path).is_ok(), "fixture");
            tokio::fs::read(path).await;
            { disk::read(path).await; use tokio::fs as disk; }
            { moved(path, to)?; use std::fs::rename as moved; }
            disk::remove_file(path)?;
            let _ = crate::files::read_bytes(path, limit)?;
            tokio::spawn(async move { owner.verify_directory(&directory)?; });
        }
        use std::fs as disk;
        mod nested {
            async fn check(path: &str) { local::read_to_string(path)?; }
            use std::fs::{self as local};
        }
        #[cfg(windows)]
        impl Host {
            async fn open() { Checked::open(path, privacy, retention)?; }
        }
        fn start() {
            let text = "async fn foo() { thread::sleep(stall) }";
            let _ = disk::read(path);
            let _ = async move { thread::sleep(stall); };
        }
        #[cfg(any(test, feature = "test-support"))]
        mod fixtures { async fn wait() { thread::sleep(stall); } }
        #[tokio::test]
        async fn fixture() { disk::write(path, ""); }
    "#,
    );
    repo.write(
        "apps/kuru-tui/src/ui/runtime_tests.rs",
        "async fn wait() { thread::sleep(stall); }",
    );
    repo.write(
        "apps/kuru-tui/tests/check.rs",
        "async fn wait() { thread::sleep(stall); }",
    );
    let errors = repo.lint_errors();
    for name in [
        "std::fs::write",
        "std::fs::rename",
        "std::fs::read_to_string",
        "std::fs::remove_file",
        "std::fs::read_link",
        "crate::files::read_bytes",
        "verify_directory",
        "std::fs::File::open",
        "revalidate",
        "std::fs::symlink_metadata",
        "kuru_platform::fs::Directory::open",
        "std::thread::sleep",
    ] {
        assert!(
            errors
                .iter()
                .any(|e| e.contains(&format!("blocking call {name} "))),
            "{errors:?}"
        );
    }
    assert_eq!(errors.len(), 12, "{errors:?}");
}

#[test]
fn package_clippy_configuration_would_shadow_the_root_and_is_rejected() {
    let repo = Repository::new();
    repo.write(
        "packages/kuru-core/clippy.toml",
        "disallowed-methods = []\n",
    );
    repo.write("apps/.clippy.toml", "");
    repo.write("packages/kuru-core/src/nested/clippy.toml", "");
    // Build output and installed Node packages are never read.
    repo.write("packages/kuru-core/target/clippy.toml", "");
    repo.write("apps/kuru-docs/node_modules/x/clippy.toml", "");
    assert_eq!(
        repo.lint_errors(),
        [
            "apps/.clippy.toml: Clippy would use this file instead of the root clippy.toml and drop its bans; keep lint configuration in the root file",
            "packages/kuru-core/clippy.toml: Clippy would use this file instead of the root clippy.toml and drop its bans; keep lint configuration in the root file",
            "packages/kuru-core/src/nested/clippy.toml: Clippy would use this file instead of the root clippy.toml and drop its bans; keep lint configuration in the root file",
        ]
    );
    // The real CLI fails on it too.
    let output = Command::new(env!("CARGO_BIN_EXE_kuru-delivery"))
        .args(["repo", "--root"])
        .arg(repo.0.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("packages/kuru-core/clippy.toml"));
}

#[test]
fn crate_and_module_allowances_of_the_ban_are_rejected_but_statements_are_not() {
    let repo = Repository::new();
    repo.write(
        "packages/kuru-core/src/lib.rs",
        "#![allow(clippy::disallowed_methods)]\n#[expect(clippy::style, reason = \"x\")]\nmod quiet;\n",
    );
    repo.write(
        "apps/kuru-tui/src/main.rs",
        "fn main() {\n    #[expect(clippy::disallowed_methods, reason = \"reviewed\")]\n    call();\n    let _ = \"#![allow(clippy::all)]\";\n}\n",
    );
    repo.write(
        "packages/kuru-core/target/debug/build.rs",
        "#![allow(warnings)]\n",
    );
    assert_eq!(
        repo.lint_errors(),
        [
            "packages/kuru-core/src/lib.rs:1: `#![allow(clippy::disallowed_methods)]` switches off every disallowed-methods ban for a whole crate or module; expect clippy::disallowed_methods on the reviewed statement instead",
            "packages/kuru-core/src/lib.rs:2: `#[expect(clippy::style, reason = \" \")]` switches off every disallowed-methods ban for a whole crate or module; expect clippy::disallowed_methods on the reviewed statement instead",
        ]
    );
}

#[test]
fn cargo_lint_tables_cannot_lower_the_ban() {
    let repo = Repository::new();
    repo.replace(
        "Cargo.toml",
        "[workspace.lints.clippy]\n",
        "[workspace.lints.clippy]\nstyle = { level = \"allow\", priority = -1 }\npedantic = \"allow\"\n",
    );
    repo.write(
        "packages/kuru-core/Cargo.toml",
        concat!(
            "[package]\nname = \"kuru-core\"\n[lints.clippy]\ndisallowed-methods = \"expect\"\n",
            include_str!("support/panic-lints.toml"),
            "[lints.rust]\nwarnings = \"allow\"\ndead_code = \"allow\"\n"
        ),
    );
    assert_eq!(
        repo.lint_errors(),
        [
            "Cargo.toml: [workspace.lints.clippy] style switches off every disallowed-methods ban; expect clippy::disallowed_methods on the reviewed statement instead",
            "packages/kuru-core/Cargo.toml: [lints.clippy] disallowed-methods switches off every disallowed-methods ban; expect clippy::disallowed_methods on the reviewed statement instead",
            "packages/kuru-core/Cargo.toml: [lints.rust] warnings switches off every disallowed-methods ban; expect clippy::disallowed_methods on the reviewed statement instead",
        ]
    );
}

#[test]
fn panic_lints_require_six_denies_or_inheritance_and_reject_local_overrides() {
    let repo = Repository::new();
    let package = "packages/kuru-core/Cargo.toml";
    repo.write(
        package,
        concat!(
            "[package]\nname = \"kuru-core\"\n[lints.clippy]\n",
            include_str!("support/panic-lints.toml")
        ),
    );
    assert!(repo.lint_errors().is_empty());
    repo.replace(
        "Cargo.toml",
        "expect_used = \"deny\"",
        "expect_used = \"warn\"",
    );
    repo.replace(
        package,
        "panic = \"deny\"",
        "restriction = { level = \"allow\", priority = -1 }",
    );
    repo.replace("apps/kuru-tui/Cargo.toml", "[lints]\nworkspace = true", "");
    repo.write(".cargo/config.toml", "[build]\nrustflags = ['--force-warn=clippy::todo','-Wclippy::panic','-A','clippy::unwrap-used']\n");
    repo.write(
        "scripts/check.sh",
        "cargo clippy -- --warn=clippy::restriction; echo done\n",
    );
    repo.replace(
        "clippy.toml",
        "allow-unwrap-in-consts = false",
        "allow-unwrap-in-consts = true",
    );
    repo.write(
        "packages/kuru-core/src/lib.rs",
        r#"
#![allow(clippy::restriction)]
#[warn(clippy::expect_used)]
mod nested {
    #[cfg_attr(unix, allow(clippy::unreachable))]
    fn quiet() {
        #[expect(clippy::expect_used)]
        let missing_reason = value.expect("missing");
        #[expect(clippy::expect_used, reason = "too broad")]
        let bundled = { second(); value.expect("missing") };
        #[expect(clippy::expect_used, reason = "selected profile is required")]
        let reviewed = selected.expect("required");
    }
}
#[cfg(feature="test-support")]
#[allow(clippy::unwrap_used)]
mod fixtures;
"#,
    );
    let errors = repo.lint_errors();
    let count = |prefix: &str| {
        errors
            .iter()
            .filter(|error| error.starts_with(prefix))
            .count()
    };
    for manifest in ["Cargo.toml", package, "apps/kuru-tui/Cargo.toml"] {
        assert!(count(manifest) > 0, "{errors:?}");
    }
    assert_eq!(count(".cargo/config.toml:"), 3, "{errors:?}");
    assert_eq!(
        count("scripts/check.sh: weakens clippy::restriction"),
        1,
        "{errors:?}"
    );
    assert_eq!(count("clippy.toml:"), 1, "{errors:?}");
    assert_eq!(count("packages/kuru-core/src/lib.rs:"), 5, "{errors:?}");
}

#[test]
fn configuration_cannot_redirect_or_allow_the_ban_from_the_command_line() {
    let repo = Repository::new();
    repo.replace(
        "packages/kuru-core/mise.toml",
        "run = \"cargo test -p kuru-core\"",
        "env.CLIPPY_CONF_DIR = \"/elsewhere\"\n[tasks.lint]\nrun = \"cargo clippy -p kuru-core -- -D warnings -A clippy::disallowed_methods\"",
    );
    repo.write(
        ".cargo/config.toml",
        "[build]\nrustflags = [\"--cap-lints\", \"warn\"]\n",
    );
    repo.write(
        ".github/workflows/lint.yml",
        "on: push\njobs:\n  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo clippy -- -Aclippy::all\n",
    );
    let errors = repo.lint_errors();
    assert_eq!(
        errors,
        [
            ".cargo/config.toml: passes --cap-lints, which lowers every disallowed-methods ban",
            "packages/kuru-core/mise.toml: allows clippy::disallowed_methods on the command line, which switches off every disallowed-methods ban",
            "packages/kuru-core/mise.toml: sets CLIPPY_CONF_DIR, which makes Clippy read another configuration instead of the root clippy.toml",
        ]
    );
    assert!(repo.errors().iter().any(|error| error
        == ".github/workflows/lint.yml: allows clippy::all on the command line, which switches off every disallowed-methods ban"));
}

#[test]
fn package_cargo_configuration_and_inline_assignments_cannot_allow_the_ban() {
    let repo = Repository::new();
    // Package tasks run in the package directory, and Cargo reads every
    // `.cargo/config{,.toml}` from there up.
    repo.write(
        "packages/kuru-core/.cargo/config.toml",
        "[build]\nrustflags = [\"-Aclippy::disallowed_methods\"]\n",
    );
    repo.write(
        "apps/.cargo/config",
        "[target.x86_64-pc-windows-msvc]\nrustflags = [\"--allow\", \"clippy::style\"]\n",
    );
    repo.write(
        "apps/kuru-tui/src/.cargo/config.toml",
        "[env]\nCLIPPY_CONF_DIR = \"/elsewhere\"\n",
    );
    repo.write(
        "packages/kuru-core/.cargo/notes.toml",
        "rustflags = [\"-Awarnings\"]\n",
    );
    repo.replace(
        "packages/kuru-core/mise.toml",
        "run = \"cargo test -p kuru-core\"",
        "run = \"RUSTFLAGS=-Aclippy::disallowed_methods cargo clippy -p kuru-core\"",
    );
    assert_eq!(
        repo.lint_errors(),
        [
            "apps/.cargo/config: allows clippy::style on the command line, which switches off every disallowed-methods ban",
            "apps/kuru-tui/src/.cargo/config.toml: sets CLIPPY_CONF_DIR, which makes Clippy read another configuration instead of the root clippy.toml",
            "packages/kuru-core/.cargo/config.toml: allows clippy::disallowed_methods on the command line, which switches off every disallowed-methods ban",
            "packages/kuru-core/mise.toml: allows clippy::disallowed_methods on the command line, which switches off every disallowed-methods ban",
        ]
    );
}

#[test]
fn item_allowances_outer_allows_and_unexplained_expectations_are_rejected() {
    let repo = Repository::new();
    repo.write(
        "apps/kuru-tui/src/capture.rs",
        concat!(
            "#[allow(clippy::disallowed_methods)]\n",
            "pub(crate) fn capture<T>(subscriber: Registry, f: impl FnOnce() -> T) -> T {\n",
            "    tracing::subscriber::with_default(subscriber, f)\n",
            "}\n",
            "#[expect(clippy::disallowed_methods, reason = \"reviewed\")]\n",
            "impl Capture {}\n",
            "#[cfg_attr(test, expect(clippy::all, reason = \"reviewed\"))]\n",
            "unsafe trait Quiet {}\n",
            "fn body() {\n",
            "    #[allow(clippy::disallowed_methods, reason = \"reviewed\")]\n",
            "    call();\n",
            "    #[expect(clippy::disallowed_methods)]\n",
            "    call();\n",
            "    #[expect(clippy::disallowed_methods, reason = \"reviewed\")]\n",
            "    call();\n",
            "    #[allow(dead_code, reason = \"unrelated\")]\n",
            "    let unused = 1;\n",
            "}\n",
        ),
    );
    assert_eq!(
        repo.lint_errors(),
        [
            "apps/kuru-tui/src/capture.rs:10: `#[allow(clippy::disallowed_methods, reason = \" \")]` allows a disallowed-methods ban and stays silent once the call is gone; use `expect` with a reason on the reviewed statement instead",
            "apps/kuru-tui/src/capture.rs:12: `#[expect(clippy::disallowed_methods)]` expects a disallowed-methods ban without a reason; add `reason = \"...\"` saying why the statement is safe",
            "apps/kuru-tui/src/capture.rs:1: `#[allow(clippy::disallowed_methods)]` on the `fn` item switches off every disallowed-methods ban for every statement in it; expect clippy::disallowed_methods on the reviewed statement instead",
            "apps/kuru-tui/src/capture.rs:5: `#[expect(clippy::disallowed_methods, reason = \" \")]` on the `impl` item switches off every disallowed-methods ban for every statement in it; expect clippy::disallowed_methods on the reviewed statement instead",
            "apps/kuru-tui/src/capture.rs:7: `#[cfg_attr(test, expect(clippy::all, reason = \" \"))]` on the `trait` item switches off every disallowed-methods ban for every statement in it; expect clippy::disallowed_methods on the reviewed statement instead",
        ]
    );
}

#[test]
fn root_configuration_must_exist_ban_every_required_method_and_give_reasons() {
    let repo = Repository::new();
    fs::remove_file(repo.0.path().join("clippy.toml")).unwrap();
    assert_eq!(
        repo.lint_errors(),
        [
            "clippy.toml: the root Clippy configuration is missing; it holds the workspace's disallowed-methods bans"
        ]
    );
    repo.write(
        "clippy.toml",
        &ROOT_CLIPPY.replace(
            "{ path = \"tracing::subscriber::set_default\", reason = ",
            "\"tracing::subscriber::set_default\", { path = \"unused\", reason = ",
        ),
    );
    repo.replace(
        "clippy.toml",
        "{ path = \"tracing_subscriber::util::SubscriberInitExt::init\", reason = \"",
        "{ path = \"tracing_subscriber::util::SubscriberInitExt::init\", reason = \"  \", old = \"",
    );
    repo.replace(
        "clippy.toml",
        "{ path = \"tracing::dispatcher::with_default\"",
        "{ path = \"tracing::dispatcher::with_defaults\"",
    );
    assert_eq!(
        repo.lint_errors(),
        [
            "clippy.toml: disallowed-methods entry 1 needs a `path` and a non-empty `reason` naming the safe alternative",
            "clippy.toml: disallowed-methods entry 10 needs a `path` and a non-empty `reason` naming the safe alternative",
            "clippy.toml: disallowed-methods must ban tracing::dispatcher::with_default",
        ]
    );
    repo.write("clippy.toml", "avoid-breaking-exported-api = false\n");
    assert_eq!(repo.lint_errors().len(), 9);
}

#[cfg(unix)]
#[tokio::test]
async fn pull_request_plan_uses_the_exact_merge_diff_including_moves_and_deletions() {
    let repo = Repository::new();
    let root = repo.0.path();
    let git = fixture_git::FixtureGit::new();
    git.git(root, &["init", "-q"]).await;
    // This unoptimized test has many await sites. Keep the process
    // capture buffers out of its stack frame for both Git and the planner.
    let tree = || {
        Box::pin(async {
            git.git(root, &["add", "-A"]).await;
            String::from_utf8(git.git(root, &["write-tree"]).await.stdout)
                .unwrap()
                .trim()
                .to_owned()
        })
    };
    let plan = async |base: &str, head: &str| {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/support/pr-checks.sh");
        let mut cmd = command::rooted(root, "bash");
        cmd.args([script, base, head])
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null");
        let result = Box::pin(command::bounded_output(
            &mut cmd,
            launch_budget::until_job_deadline(),
            65536,
        ))
        .await
        .unwrap();
        assert_eq!(result.status.success(), base != "missing", "{result:?}");
        String::from_utf8(result.stdout).unwrap()
    };
    fn batches(plan: &str) -> Vec<String> {
        let raw = plan
            .lines()
            .find_map(|line| line.strip_prefix("batches="))
            .expect("missing PR matrix");
        let scheduled: Vec<serde_json::Value> = serde_json::from_str(raw).unwrap();
        scheduled
            .iter()
            .enumerate()
            .map(|(index, batch)| {
                assert_eq!(batch["id"], index + 1);
                batch["tests"].as_str().unwrap().to_owned()
            })
            .collect()
    }
    let original = repo.write("packages/kuru-core/src/lib.rs", "pub fn first() {}");
    let delivery = repo.write(
        "packages/kuru-delivery/Cargo.toml",
        "[package]\nname='kuru-delivery'\n",
    );
    let before_action = tree().await;
    repo.write(".github/actions/rustsec/action.yml", "runs: {}");
    let action = plan(&before_action, &tree().await).await;
    assert_eq!(batches(&action), ["//packages/kuru-delivery:test"]);
    assert!(action.contains("lint:tooling"));
    fs::remove_file(delivery).unwrap();
    let base = tree().await;
    repo.write("apps/kuru-docs/guide/renamed\ntests=bogus.md", "Guide");
    repo.write("openspec/changes/archive/record/tasks.md", "Done");
    let docs = tree().await;
    let result = plan(&base, &docs).await;
    assert!(
        result.contains("docs:check") && batches(&result) == [""],
        "{result}"
    );
    assert!(!result.contains("bogus"));
    assert!(result.starts_with("hosts=[\"ubuntu-latest\"]\n"));
    assert!(plan("missing", &docs).await.is_empty());

    fs::remove_file(original).unwrap();
    let deletion = tree().await;
    let result = plan(&docs, &deletion).await;
    let native = "hosts=[\"ubuntu-latest\",\"macos-latest\",\"windows-latest\"]\n";
    assert!(result.starts_with(native), "{result}");
    assert!(
        batches(&result) == ["//packages/kuru-core:test"],
        "{result}"
    );
    repo.write("apps/kuru-tui/src/new.rs", "pub fn first() {}");
    let moved = tree().await;
    let both = ["//apps/kuru-tui:test //packages/kuru-core:test"];
    let result = plan(&docs, &moved).await;
    assert!(batches(&result) == both, "{result}");
    repo.write("Cargo.lock", "shared");
    let shared = tree().await;
    assert!(batches(&plan(&moved, &shared).await) == both);
    assert!(plan(&moved, &shared).await.starts_with(native));
    repo.write(
        "apps/kuru-tui/Cargo.toml",
        "[package]\nname='kuru'\n[dependencies]\nkuru-runtime.workspace = true\n",
    );
    repo.write(
        "packages/kuru-runtime/Cargo.toml",
        "[package]\nname='kuru-runtime'\n[dependencies]\nkuru-core = { workspace = true }\n",
    );
    let library = "packages/kuru-core/src/lib.rs";
    let api = "fn score() { calculate(1); }\npub fn decide() { score(); }\n";
    repo.write(library, api);
    repo.write(
        "packages/kuru-runtime/src/lib.rs",
        "pub fn choose() { kuru_core::decide(); }\n",
    );
    repo.write(
        "apps/kuru-tui/tests/render.rs",
        "#[test]\nfn trace() { kuru_runtime::choose(); }\n#[test]\nfn other() { score(); }\n",
    );
    // A same-named call in a crate without a dependency is unrelated.
    repo.write(
        "packages/independent/Cargo.toml",
        "[package]\nname='independent'\n",
    );
    repo.write(
        "packages/independent/tests/fake.rs",
        "#[test]\nfn collision() { decide(); }\n",
    );
    let initial = tree().await;
    repo.write(library, &api.replace('1', "2"));
    let revised = tree().await;
    let result = plan(&initial, &revised).await;
    assert!(batches(&result) == both, "{result}");
    assert!(result.starts_with(native));

    // The same receiver name can belong both to a library API and to
    // a private test helper that never appears in a consumer's build.
    Box::pin(async {
        let owner = "packages/kuru-core/src/service.rs";
        let helper = "packages/kuru-core/src/service/checks/detail.rs";
        let interface = "mod service;\npub struct Public;\nimpl Public {\n    pub fn decide(self) { check(1); }\n}\n";
        let fixture = "impl Probe {\n    fn decide(self) { check(2); }\n}\n";
        let gate = "#[cfg(test)]\nmod checks;\n";
        repo.write(library, interface);
        repo.write("packages/kuru-runtime/src/lib.rs", "pub fn choose() { kuru_core::Public.decide(); }\n");
        let parent = repo.write(owner, gate);
        let module = repo.write("packages/kuru-core/src/service/checks.rs", "mod detail;\n");
        let detail = repo.write(helper, fixture);
        let start = tree().await;
        repo.write(helper, &fixture.replace('2', "3"));
        let changed = tree().await;
        assert_eq!(batches(&plan(&start, &changed).await), ["//packages/kuru-core:test"]);
        repo.write(library, &interface.replace('1', "4"));
        assert_eq!(batches(&plan(&start, &tree().await).await), both);
        repo.write(library, interface);
        repo.write(owner, "#[cfg(any(test, feature = \"helpers\"))]\nmod checks;\n");
        let exposed = tree().await;
        assert_eq!(batches(&plan(&exposed, &start).await), both);
        repo.write(helper, fixture);
        assert_eq!(batches(&plan(&exposed, &tree().await).await), both);
        repo.write(owner, &format!("{gate}#[cfg(not(test))]\npub mod checks;\n"));
        let shared = tree().await;
        repo.write(helper, &fixture.replace('2', "3"));
        assert_eq!(batches(&plan(&shared, &tree().await).await), both);
        let restricted = "#[cfg(test)]\npub(crate) mod checks;\n";
        repo.write(owner, restricted);
        let test_only = tree().await;
        repo.write(helper, fixture);
        assert_eq!(batches(&plan(&test_only, &tree().await).await), ["//packages/kuru-core:test"]);
        // A second declaration or an absent test gate keeps the broad trace.
        for declaration in [
            format!("#[cfg(not(test))]\nmod checks;\n{restricted}"),
            "pub(crate) mod checks;\n".to_owned(),
        ] {
            repo.write(owner, &declaration);
            let before = tree().await;
            repo.write(helper, &fixture.replace('2', "3"));
            assert_eq!(batches(&plan(&before, &tree().await).await), both);
            repo.write(helper, fixture);
        }
        for file in [detail, module, parent] {
            fs::remove_file(file).unwrap();
        }
        repo.write("packages/kuru-runtime/src/lib.rs", "pub fn choose() { kuru_core::decide(); }\n");
    })
    .await;

    repo.write(library, &api.replace("pub fn", "fn"));
    let private = tree().await;
    let result = plan(&initial, &private).await;
    assert!(
        batches(&result) == ["//packages/kuru-core:test"],
        "{result}"
    );

    // The first parent already uses dep-one. Adding a dependency to the
    // terminal alone must not run unrelated native packages. A change in
    // core also reaches the terminal through runtime, including when the
    // dependency has just entered the lock.
    let manifest =
        "[workspace]\nresolver = \"3\"\n[workspace.dependencies]\ndep-one = \"=1.0.0\"\n";
    let record = |name: &str, dependencies: &[&str]| {
        let edges = dependencies
            .iter()
            .map(|id| format!(" \"{id}\",\n"))
            .collect::<String>();
        format!(
            "[[package]]\nname = \"{name}\"\nversion = \"1.0.0\"\ndependencies = [\n{edges}]\n\n"
        )
    };
    let lock = format!(
        "version = 4\n\n{}{}{}{}[[package]]\nname = \"dep-one\"\nversion = \"1.0.0\"\nsource = \"registry+fixture\"\n\n",
        record("kuru", &["kuru-runtime"]),
        record("kuru-runtime", &["kuru-core"]),
        record("kuru-core", &[]),
        record("independent", &["dep-one"])
    );
    repo.write("Cargo.toml", manifest);
    repo.write("Cargo.lock", &lock);
    let locked = tree().await;
    // A shipping-only profile applies to all native packages, while test
    // builds still use their own profiles. Exercise removal and overrides.
    Box::pin(async {
        let profile = format!("{manifest}[profile.release]\nlto = \"thin\"\n");
        repo.write("Cargo.toml", &profile);
        let release = tree().await;
        repo.write(
            "Cargo.toml",
            &format!("{profile}\n[profile.release.package.kuru]\nopt-level = \"z\"\n"),
        );
        let overrides = tree().await;
        for (from, to) in [
            (&locked, &release),
            (&release, &overrides),
            (&overrides, &release),
            (&release, &locked),
        ] {
            let run = plan(from, to).await;
            assert!(run.starts_with(native), "{run}");
            assert!(run.contains("\nshared=false\n"), "{run}");
            assert!(
                run.contains(r#"batches=[{"id":1,"tests":"","package":true}]"#),
                "{run}"
            );
        }
        repo.write(
            "Cargo.toml",
            &format!("{profile}[profile.test]\ndebug = 0\n"),
        );
        let mixed = tree().await;
        let run = plan(&locked, &mixed).await;
        let groups = batches(&run);
        assert_eq!(groups.len(), 2, "{run}");
        assert_eq!(groups[0].split_whitespace().count(), 4, "{run}");
        assert!(
            groups[1].is_empty() && run.contains(r#""package":true"#),
            "{run}"
        );
        assert!(!plan(&release, &mixed).await.contains(r#""package":true"#));

        repo.write("Cargo.toml", manifest);
        for path in [
            "packages/kuru-memory/support/dolt-assets.json",
            "packages/kuru-connectors/support/speech-model.json",
        ] {
            repo.write(path, "{}");
            let run = plan(&locked, &tree().await).await;
            assert!(
                run.starts_with(native) && run.contains(r#""package":true"#),
                "{run}"
            );
            fs::remove_file(root.join(path)).unwrap();
        }
    })
    .await;
    // A member can change its default features without touching Cargo.lock.
    let core_path = "packages/kuru-core/Cargo.toml";
    let original = fs::read_to_string(root.join(core_path)).unwrap();
    repo.write(
        core_path,
        &format!("{original}\n[features]\ndefault = [\"extra\"]\nextra = []\n"),
    );
    assert_eq!(
        batches(&plan(&locked, &tree().await).await),
        ["//apps/kuru-tui:test //packages/kuru-core:test //packages/kuru-runtime:test"]
    );
    repo.write(core_path, &original);
    // Keep the temporary root metadata and alternate edges local to this case.
    Box::pin(async {
        repo.write("Cargo.toml", &format!("# Pinned versions\n\n{manifest}"));
        let annotated = tree().await;
        for selection in [
            plan(&locked, &annotated).await,
            plan(&annotated, &locked).await,
        ] {
            assert_eq!(batches(&selection), [""], "{selection}");
            assert!(selection.contains("\nshared=false\n"), "{selection}");
        }

        // A line that begins with '#' inside a multiline value is actual data.
        let metadata = format!("{manifest}\n[workspace.metadata]\nmessage = '''\n# text\n'''\n");
        repo.write("Cargo.toml", &metadata);
        let multiline = tree().await;
        repo.write("Cargo.toml", &metadata.replace("# text", "# changed"));
        assert!(
            plan(&multiline, &tree().await)
                .await
                .contains("\nshared=true\n")
        );
        repo.write("Cargo.toml", manifest);

        let qualify = |edge: &str| lock.replace(" \"dep-one\",", &format!(" \"{edge}\","));
        repo.write("Cargo.lock", &qualify("dep-one 1.0.0"));
        let qualified = tree().await;
        assert_eq!(
            batches(&plan(&locked, &qualified).await),
            ["//packages/independent:test"]
        );
        repo.write("Cargo.lock", &qualify("different 1.0.0"));
        for selection in [
            plan(&locked, &tree().await).await,
            plan(&qualified, &locked).await,
        ] {
            assert!(selection.contains("\nshared=true\n"), "{selection}");
        }
        repo.write("Cargo.lock", &lock);
    })
    .await;
    let leaf = lock.replace(" \"kuru-runtime\",", " \"dep-one\",\n \"kuru-runtime\",");
    repo.write("Cargo.lock", &leaf);
    let terminal = tree().await;
    let result = plan(&locked, &terminal).await;
    assert_eq!(batches(&result), ["//apps/kuru-tui:test"], "{result}");
    assert!(result.starts_with(native));

    // Enabling a crate feature can add an edge to an existing external
    // crate without adding an edge to the application itself.
    let feature = lock.replace(
        "source = \"registry+fixture\"",
        "source = \"registry+fixture\"\ndependencies = [\n \"codec 2.0.0\",\n]",
    );
    repo.write("Cargo.lock", &feature);
    assert_eq!(
        batches(&plan(&locked, &tree().await).await),
        ["//packages/independent:test"]
    );
    repo.write("packages/kuru-core/src/lib.rs", "pub fn revised() {}");
    assert_eq!(
        batches(&plan(&locked, &tree().await).await),
        ["//packages/independent:test //packages/kuru-core:test"]
    );
    repo.write(library, &api.replace("pub fn", "fn"));

    let root_addition =
        format!("{manifest}dep-two = {{ version = \"=1.0.0\", default-features = false }}\n");
    let updated = format!(
        "{}[[package]]\nname = \"dep-two\"\nversion = \"1.0.0\"\nsource = \"registry+fixture\"\n\n",
        lock.replace(
            &record("kuru-core", &[]),
            &record("kuru-core", &["dep-two"])
        )
    );
    repo.write("Cargo.toml", &root_addition);
    repo.write("Cargo.lock", &updated);
    let core = tree().await;
    let result = plan(&locked, &core).await;
    let with_features = root_addition.replace(
        "false }",
        "false, features = [\n  \"std\",\n  \"read\",\n] }",
    );
    repo.write("Cargo.toml", &with_features);
    let features = tree().await;
    assert_eq!(batches(&plan(&locked, &features).await), batches(&result));
    repo.write("Cargo.toml", &with_features.replace("  \"read\",\n", ""));
    // Both comparisons add the same direct lock edge. Without that edge
    // the planner would go broad even if it accepted a fragment of a list.
    let edge_only = tree().await;
    repo.write("Cargo.lock", &lock);
    let partial = tree().await;
    repo.write("Cargo.lock", &updated);
    assert_eq!(batches(&plan(&partial, &edge_only).await), batches(&result));
    let fragment = plan(&partial, &features).await;
    assert!(fragment.contains("\nshared=true\n"), "{fragment}");
    repo.write(
        "Cargo.toml",
        &with_features.replace("  \"read\",", "  \"read\", # new"),
    );
    assert!(
        plan(&locked, &tree().await)
            .await
            .contains("\nshared=true\n")
    );
    repo.write("Cargo.toml", &root_addition);
    assert_eq!(
        batches(&result),
        ["//apps/kuru-tui:test //packages/kuru-core:test //packages/kuru-runtime:test"],
        "{result}"
    );
    assert_eq!(
        batches(&plan(&core, &locked).await)[0]
            .split_whitespace()
            .count(),
        4
    );
    repo.write(
        "Cargo.lock",
        &updated.replace("version = \"1.0.0\"\nsource", "version = \"1.1.0\"\nsource"),
    );
    assert_eq!(
        batches(&plan(&locked, &tree().await).await)[0]
            .split_whitespace()
            .count(),
        4
    );
    repo.write("Cargo.lock", &updated);
    repo.write(
        "Cargo.toml",
        &format!("{root_addition}\n[profile.dev]\ndebug = false\n"),
    );
    let profile = tree().await;
    for selection in [plan(&locked, &profile).await, plan(&profile, &core).await] {
        assert_eq!(batches(&selection)[0].split_whitespace().count(), 4);
        assert!(selection.contains("\nshared=true\n"), "{selection}");
    }
    assert!(result.contains("\nshared=false\n"), "{result}");

    // Four owners fit one worker. The fifth begins a second. A shared
    // dependency still requires every owner exactly once in either case.
    let four = batches(&plan(&moved, &private).await);
    assert_eq!(four.len(), 1);
    assert_eq!(four[0].split_whitespace().count(), 4);
    for owner in ["a", "b", "c", "d", "e"] {
        repo.write(&format!("packages/{owner}/Cargo.toml"), "[package]\n");
        let broad = tree().await;
        let groups = batches(&plan(&moved, &broad).await);
        let expected = 5 + (owner.as_bytes()[0] - b'a') as usize;
        assert_eq!(groups.len(), expected.div_ceil(4));
        let mut seen = std::collections::BTreeSet::new();
        for group in &groups {
            assert!((1..=4).contains(&group.split_whitespace().count()));
            for task in group.split_whitespace() {
                assert!(seen.insert(task), "duplicate {task}");
                let address = task
                    .strip_prefix("//")
                    .unwrap()
                    .strip_suffix(":test")
                    .unwrap();
                assert!(root.join(address).join("Cargo.toml").is_file());
            }
        }
        assert_eq!(seen.len(), expected);
    }

    // One shared edit can reach hundreds of tests in multiple packages.
    // Keep the same selected tasks, but never put the long runs together.
    let large = |call: &str, count: usize| {
        (0..count)
            .map(|i| format!("#[test]\nfn sample_{i}() {{ {call}(); }}\n"))
            .collect::<String>()
    };
    repo.write(library, api);
    repo.write(
        "apps/kuru-tui/tests/render.rs",
        &large("kuru_runtime::choose", 199),
    );
    repo.write(
        "packages/kuru-runtime/tests/test.rs",
        &large("kuru_core::decide", 200),
    );
    let before = tree().await;
    repo.write(library, &api.replace('1', "2"));
    let layout = plan(&before, &tree().await).await;
    assert_eq!(
        batches(&layout),
        [
            "//apps/kuru-tui:test //packages/kuru-core:test",
            "//packages/kuru-runtime:test"
        ],
        "{layout}"
    );
    repo.write(library, api);
    repo.write(
        "apps/kuru-tui/tests/render.rs",
        &large("kuru_runtime::choose", 200),
    );
    let before = tree().await;
    repo.write(library, &api.replace('1', "2"));
    let layout = plan(&before, &tree().await).await;
    assert_eq!(
        batches(&layout),
        [
            "//packages/kuru-core:test",
            "//apps/kuru-tui:test",
            "//packages/kuru-runtime:test"
        ],
        "{layout}"
    );

    // No caller in the package means the runner chooses every local
    // test. This costs the same as a matched suite of the same size.
    let runtime = "packages/kuru-runtime/tests/test.rs";
    let suite = large("kuru_core::decide", 201);
    repo.write(runtime, &suite);
    let before = tree().await;
    repo.write("apps/kuru-tui/tests/new.rs", "#[test]\nfn one() {}\n");
    repo.write("packages/kuru-runtime/src/unused.rs", "fn unused() {}\n");
    let separate = ["//apps/kuru-tui:test", "//packages/kuru-runtime:test"];
    assert_eq!(batches(&plan(&before, &tree().await).await), separate);
    // The owner has a genuine local match now, so both fit on one worker.
    repo.write(runtime, &suite.replacen("decide()", "decide_again()", 1));
    assert_eq!(
        batches(&plan(&before, &tree().await).await),
        ["//apps/kuru-tui:test //packages/kuru-runtime:test"]
    );
    // A removed test requires all 200 remaining ones, even with a match.
    repo.write(
        runtime,
        &large("kuru_core::decide", 200).replacen("decide()", "decide_again()", 1),
    );
    assert_eq!(batches(&plan(&before, &tree().await).await), separate);

    // An integration test can import a support module owned by a
    // different crate, without declaring a Cargo dependency on it.
    let bridge = "packages/kuru-core/tests/support/setup.rs";
    let inner = "packages/kuru-core/tests/support/cleanup.rs";
    let root_test = "apps/kuru-tui/tests/installer.rs";
    repo.write(
        root_test,
        "#[path = \"../../../packages/kuru-core/tests/support/setup.rs\"]\nmod setup;\n#[test]\nfn install() { setup::run(); }\n",
    );
    repo.write(
        bridge,
        "#[path = \"cleanup.rs\"]\nmod cleanup;\npub fn run() { cleanup::check(); }\n",
    );
    repo.write(inner, "pub fn check() {}\n");
    let baseline = tree().await;
    repo.write(inner, "pub fn check() { assert!(true); }\n");
    let indirect = tree().await;
    repo.write(bridge, "pub fn run() {}\n");
    let direct = tree().await;
    repo.write(
        "packages/kuru-core/tests/other/setup.rs",
        "pub fn run() {}\n",
    );
    let unrelated = tree().await;
    repo.write(root_test, "#[test]\nfn unrelated() {}\n");
    assert_eq!(batches(&plan(&baseline, &indirect).await), both);
    assert_eq!(batches(&plan(&indirect, &direct).await), both);
    assert_eq!(
        batches(&plan(&direct, &unrelated).await),
        ["//packages/kuru-core:test"]
    );

    fn arm(plan: &str) -> Vec<String> {
        let raw = plan
            .lines()
            .find_map(|line| line.strip_prefix("include="))
            .unwrap_or("[]");
        let entries: Vec<serde_json::Value> = serde_json::from_str(raw).unwrap();
        entries
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                assert_eq!(entry["os"], "windows-11-arm");
                assert_eq!(entry["batch"]["id"], index + 1);
                entry["batch"]["tests"].as_str().unwrap().to_owned()
            })
            .collect()
    }
    // Windows platform probes run independently of app builds on x64.
    repo.write("packages/kuru-platform/Cargo.toml", "[package]\n");
    repo.write("packages/kuru-connectors/Cargo.toml", "[package]\n");
    repo.write("packages/kuru-memory/Cargo.toml", "[package]\n");
    let before = tree().await;
    repo.write(root_test, "#[test]\nfn changed_app() {}\n");
    repo.write("packages/kuru-platform/src/unix.rs", "fn local() {}\n");
    let ordinary = plan(&before, &tree().await).await;
    assert_eq!(
        batches(&ordinary),
        ["//apps/kuru-tui:test //packages/kuru-platform:test"]
    );
    assert!(!ordinary.contains("windows-11-arm"));
    repo.write(
        "packages/kuru-platform/src/windows/process/probe.rs",
        "#[test]\nfn check_launch() {}\n",
    );
    let windows = tree().await;
    for selection in [plan(&before, &windows).await, plan(&windows, &before).await] {
        assert!(selection.starts_with(native), "{selection}");
        assert_eq!(
            batches(&selection),
            ["//apps/kuru-tui:test", "//packages/kuru-platform:test"]
        );
        assert_eq!(arm(&selection), ["//packages/kuru-platform:test"]);
    }

    // Windows-specific modules select each eligible owner once on Arm.
    // The other hosts retain the same grouped and dedicated batches.
    repo.write("packages/kuru-connectors/src/windowsill.rs", "fn sill() {}");
    repo.write("apps/kuru-tui/tests/windows_cli.rs", "#[test]\nfn cli() {}");
    repo.write("packages/kuru-memory/src/windows.rs", "fn db() {}");
    repo.write("packages/kuru-runtime/src/windows_tests.rs", "fn run() {}");
    let excluded = tree().await;
    assert!(!plan(&windows, &excluded).await.contains("windows-11-arm"));
    repo.write(
        "packages/kuru-connectors/src/windows_shell.rs",
        "fn cmd() {}",
    );
    repo.write(
        "packages/kuru-connectors/src/jobs/tests/windows_profiles.rs",
        "#[test]\nfn profile() {}",
    );
    repo.write("packages/kuru-platform/src/fs/windows.rs", "fn read() {}");
    let mixed = tree().await;
    let owners = [
        "//packages/kuru-connectors:test",
        "//packages/kuru-platform:test",
    ];
    let selection = plan(&excluded, &mixed).await;
    assert!(selection.starts_with(native), "{selection}");
    assert_eq!(arm(&selection), owners);
    assert_eq!(batches(&selection), [owners.join(" ")]);
    let with_probe = plan(&before, &mixed).await;
    assert_eq!(arm(&with_probe), owners);
    assert!(batches(&with_probe).iter().any(|batch| batch == owners[1]));
    repo.write(
        "packages/kuru-connectors/src/tools/profiles/windows/files.ps1",
        "Get-Item",
    );
    let script = plan(&mixed, &tree().await).await;
    assert!(script.starts_with(native), "{script}");
    assert_eq!(arm(&script), ["//packages/kuru-connectors:test"]);

    // Later changes in this checkout must never change the earlier plan.
    assert_eq!(
        plan(&docs, &docs).await,
        "hosts=[\"ubuntu-latest\"]\nshared=false\ntools=github:aligned-team/cospec\nchecks=cospec:validate cospec:managed:check\nbatches=[{\"id\":1,\"tests\":\"\"}]\n"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn pr_platform_coverage_replaces_one_direct_windows_x64_test() {
    let repo = Repository::new();
    let root = repo.0.path();
    let git = fixture_git::FixtureGit::new();
    git.git(root, &["init", "-q"]).await;
    let commit = async |file: &str| {
        repo.write(file, "new file");
        git.git(root, &["add", "-A"]).await;
        git.git(
            root,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "-qm",
                "fixture",
            ],
        )
        .await;
    };
    // Run the real batch loop. Record only the dispatch boundaries.
    let workflow: serde_yaml_ng::Value =
        serde_yaml_ng::from_str(include_str!("../../../.github/workflows/pull-request.yml"))
            .unwrap();
    let step = workflow["jobs"]["checks"]["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "Test changed packages")
        .unwrap();
    let script = format!(
        r#"mise() {{
    echo "$*"
    if [[ $2 == //packages/kuru-platform:coverage ]]; then
        echo "$CARGO_BUILD_TARGET"
        return "$COVERAGE_STATUS"
    fi
}}
{}"#,
        step["run"].as_str().unwrap()
    );
    repo.write(
        "packages/kuru-delivery/support/pr-tests.sh",
        "echo \"filtered $3\"\n",
    );
    repo.write(
        "target/kuru-platform-coverage.lcov",
        "LF:12\nLH:10\nLF:13\nLH:13\n",
    );
    let run = async |os: &str, arch: &str, status: i32| {
        let mut cmd = command::rooted(root, "bash");
        cmd.args(["-eo", "pipefail", "-c", &script])
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("INSTRUMENT", "skipped")
            .env("KEYRING", "skipped")
            .env("RUNNER_OS", os)
            .env("RUNNER_ARCH", arch)
            .env(
                "TESTS",
                "//packages/kuru-platform:test //packages/kuru-core:test",
            )
            .env("COVERAGE_STATUS", status.to_string())
            .env_remove("CARGO_BUILD_TARGET");
        let result = Box::pin(command::bounded_output(
            &mut cmd,
            launch_budget::until_job_deadline(),
            4096,
        ))
        .await
        .unwrap();
        assert_eq!(result.status.code(), Some(status), "{result:?}");
        String::from_utf8(result.stdout).unwrap()
    };
    commit("base").await;
    commit("packages/kuru-platform/src/lib.rs").await;
    let ordinary = "filtered //packages/kuru-platform:test\nfiltered //packages/kuru-core:test\n";
    for (os, arch) in [("Windows", "ARM64"), ("Linux", "X64"), ("macOS", "ARM64")] {
        assert_eq!(run(os, arch, 0).await, ordinary);
    }
    let covered = "install aqua:taiki-e/cargo-llvm-cov\n\
                   run //packages/kuru-platform:setup\n\
                   run //packages/kuru-platform:coverage\n\
                   x86_64-pc-windows-msvc\n";
    assert_eq!(
        run("Windows", "X64", 0).await,
        format!("{covered}filtered //packages/kuru-core:test\n")
    );
    assert_eq!(
        run("Windows", "X64", 23).await,
        format!("{covered}kuru-platform lines: 23/25 (92.00%)\n")
    );
    commit("Cargo.lock").await;
    assert_eq!(run("Windows", "X64", 0).await, ordinary);
}

#[cfg(unix)]
#[tokio::test]
async fn pr_filters_keep_changed_tests_and_fall_back_without_swallowing_failures() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repository::new();
    let root = repo.0.path();
    let git = fixture_git::FixtureGit::new();
    git.git(root, &["init", "-q"]).await;
    // Capture the exact argument vector before libtest. No fixture text
    // should be interpreted as commands or as cargo options.
    let stub = repo.write(
        "bin/mise",
        r#"#!/bin/sh
echo "invoke $*"
# A spawned headless command reads stdin until EOF. It must never
# receive the selector's unprocessed filters, even in the first batch.
if IFS= read -r unexpected; then
    echo "test received another filter on stdin: $unexpected" >&2
    exit 24
fi
case "$OUTCOME" in
  fail) exit 23 ;;
  late) case "$*" in *case_085_*) exit 27 ;; esac
        echo 'test result: ok. 1 passed; 0 failed' ;;
  empty) echo 'test result: ok. 0 passed; 0 failed' ;;
  *) echo 'test result: ok. 1 passed; 0 failed' ;;
esac
"#,
    );
    fs::set_permissions(stub, fs::Permissions::from_mode(0o755)).unwrap();
    // Keep Git's output buffers off this test's stack across the many
    // checked revisions, as in the companion planning fixture.
    let tree = || {
        Box::pin(async {
            git.git(root, &["add", "-A"]).await;
            String::from_utf8(git.git(root, &["write-tree"]).await.stdout)
                .unwrap()
                .trim()
                .to_owned()
        })
    };
    let select_for = async |base: &str, head: &str, task: &str, outcome: &str, expected: i32| {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/support/pr-tests.sh");
        let mut command = command::rooted(root, "bash");
        // Full-suite fallback inherits the caller's input. Leave the script's
        // own filter stream intact for the stub's read above.
        command
            .stdin(std::process::Stdio::null())
            .args([script, base, head, task])
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("OUTCOME", outcome)
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    root.join("bin").display(),
                    std::env::var("PATH").unwrap()
                ),
            );
        // The fixture invokes the process driver at many await points. Keep
        // its bounded capture buffers off the default test thread stack.
        let result = Box::pin(command::bounded_output(
            &mut command,
            launch_budget::until_job_deadline(),
            65536,
        ))
        .await
        .unwrap();
        assert_eq!(result.status.code(), Some(expected), "{result:?}");
        String::from_utf8(result.stdout)
            .unwrap()
            .lines()
            .filter_map(|line| line.strip_prefix("invoke ").map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let select = async |base: &str, head: &str, outcome: &str, expected: i32| {
        select_for(base, head, "//packages/kuru-core:test", outcome, expected).await
    };
    let source = "packages/kuru-core/src/lib.rs";
    let old = "#[test]\nfn adjacent() {\n    assert!(true);\n}\n#[test]\nfn changed() {\n    assert!(false);\n}\n";
    repo.write(source, old);
    let base = tree().await;
    repo.write(source, &old.replace("false", "true"));
    repo.write(
        "packages/kuru-core/tests/unusual\n--ignored.rs",
        "#[tokio::test(flavor = \"current_thread\")]\nasync fn added() {}\n",
    );
    let edited = tree().await;
    let full = "run //packages/kuru-core:test";
    let filtered = "run //packages/kuru-core:test -- -- added changed";
    assert_eq!(select(&base, &edited, "ok", 0).await, [filtered]);
    assert_eq!(select(&base, &edited, "empty", 0).await, [filtered, full]);
    assert_eq!(select(&base, &edited, "fail", 23).await, [filtered]);
    assert_eq!(select(&edited, &base, "ok", 0).await, [full]);
    // Windows owners use the same filters. Editing an embedded script
    // still requires the full owner, even with a matching Rust test.
    let connectors = "//packages/kuru-connectors:test";
    let profiles = "packages/kuru-connectors/src/jobs/tests/windows_profiles.rs";
    let script = "packages/kuru-connectors/src/tools/profiles/windows/files.ps1";
    repo.write(script, "Get-Item");
    repo.write(
        "packages/kuru-connectors/src/windows_shell.rs",
        r#"const SCRIPT: &str = include_str!("tools/profiles/windows/files.ps1");"#,
    );
    repo.write(profiles, old);
    let prior = tree().await;
    repo.write(profiles, &old.replace("false", "true"));
    assert_eq!(
        select_for(&prior, &tree().await, connectors, "ok", 0).await,
        [format!("run {connectors} -- -- changed")]
    );
    repo.write(script, "Get-ChildItem");
    assert_eq!(
        select_for(&prior, &tree().await, connectors, "ok", 0).await,
        [format!("run {connectors}")]
    );
    // An independent Rust edit still uses its normal filters when a leaf
    // adds a dependency. The changed dependency and all of its consumers
    // get the entire package even when a Rust filter would match.
    let lock = "version = 4\n\n[[package]]\nname = \"kuru\"\nversion = \"1.0.0\"\ndependencies = [\n \"kuru-core\",\n]\n\n[[package]]\nname = \"kuru-core\"\nversion = \"1.0.0\"\ndependencies = [\n \"serde\",\n]\n";
    repo.write("Cargo.lock", lock);
    let pinned = tree().await;
    let path = "packages/kuru-core/Cargo.toml";
    let version = fs::read_to_string(root.join(path)).unwrap();
    repo.write(path, &format!("{version}\n[features]\ndefault = []\n"));
    assert_eq!(
        select_for(&pinned, &tree().await, "//apps/kuru-tui:test", "ok", 0).await,
        ["run //apps/kuru-tui:test"]
    );
    repo.write(path, &version);
    repo.write(source, old);
    repo.write(
        "Cargo.lock",
        &lock.replace(" \"kuru-core\",", " \"kuru-core\",\n \"serde\","),
    );
    let leaf = tree().await;
    assert_eq!(
        select(&pinned, &leaf, "ok", 0).await,
        ["run //packages/kuru-core:test -- -- changed"]
    );
    repo.write(
        "Cargo.lock",
        &lock.replace(" \"serde\",", " \"helper\",\n \"serde\","),
    );
    let dependency = tree().await;
    assert_eq!(select(&pinned, &dependency, "ok", 0).await, [full]);
    repo.write(source, &old.replace("false", "true"));

    repo.write("packages/kuru-core/src/helper.rs", "fn helper() {}");
    let helper = tree().await;
    assert_eq!(select(&edited, &helper, "ok", 0).await, [full]);
    repo.write("Cargo.lock", "# shared dependency input");
    let shared = tree().await;
    assert_eq!(select(&base, &shared, "ok", 0).await, [full]);
    assert!(select("bad-revision", &shared, "ok", 128).await.is_empty());

    // A list that fits by count can still overflow a Windows shell. Keep
    // every name, including the final partial batch, on the native task.
    let long_source = "packages/kuru-core/tests/long.rs";
    let before = tree().await;
    let names: Vec<_> = (0..151)
        .map(|i| format!("case_{i:03}_{}", "long_test_name_".repeat(6)))
        .collect();
    let prefix = format!("{full} -- -- ");
    for length in [127, names.len()] {
        repo.write(
            long_source,
            &names[..length]
                .iter()
                .map(|name| format!("#[test]\nfn {name}() {{}}\n"))
                .collect::<String>(),
        );
        let head = tree().await;
        let runs = select(&before, &head, "ok", 0).await;
        assert!(runs.len() >= 2);
        let mut dispatched = Vec::new();
        for run in &runs {
            let args = run.strip_prefix(&prefix).unwrap();
            assert!(args.len() <= 6144);
            dispatched.extend(args.split_whitespace());
        }
        assert_eq!(dispatched, names[..length]);
        let empty = select(&before, &head, "empty", 0).await;
        assert_eq!(empty.last().unwrap(), full);
        assert_eq!(&empty[..runs.len()], &runs);
        assert_eq!(empty.len(), runs.len() + 1);
        let late = select(&before, &head, "late", 27).await;
        assert_eq!(late, runs[..2]);
    }
    repo.write(
        long_source,
        &format!("#[test]\nfn {}() {{}}\n", "x".repeat(6145)),
    );
    assert_eq!(select(&before, &tree().await, "ok", 0).await, [full]);

    // A Windows-only fixture helper can change alongside an unrelated
    // test. The existing native case calls it through another function.
    let host = "packages/kuru-core/tests/support/host.rs";
    let native = "packages/kuru-core/tests/native.rs";
    repo.write(
        host,
        "impl Host {\n    pub fn committed(&self) {\n        send(1);\n    }\n}\n",
    );
    repo.write(
        native,
        r#"#![cfg(windows)]
fn submit(host: &Host) {
    host.committed();
}
#[test]
fn unrelated() {
    check(0);
}
#[tokio::test]
async fn existing_native() {
    // A closure ending on a call must not close the outer test.
    let _callback = || { run() };
    submit(&host());
}
#[test]
fn adjacent() {
    check(1);
}
"#,
    );
    let before = tree().await;
    repo.write(
        host,
        "impl Host {\n    pub fn committed(&self) {\n        send(2);\n    }\n}\n",
    );
    let helper_only = tree().await;
    repo.write(source, old);
    let mixed = tree().await;
    // A subsequent worktree edit must not change either selection.
    repo.write(native, "");
    assert_eq!(
        select(&before, &helper_only, "ok", 0).await,
        [format!("{full} -- -- existing_native")]
    );
    assert_eq!(
        select(&before, &mixed, "ok", 0).await,
        [format!("{full} -- -- changed existing_native")]
    );

    repo.write(
        "apps/kuru-tui/Cargo.toml",
        "[package]\nname='kuru'\n[dependencies]\nkuru-core.workspace = true\n",
    );
    let shared = "fn hidden() { check(1); }\npub fn measure() { hidden(); }\n";
    let calls = "fn call() { kuru_core::measure(); }\n#[test]\nfn indirect() { call(); }\n#[test]\nfn unrelated() { check(1); }\n";
    let consumer = "apps/kuru-tui/tests/reader.rs";
    repo.write(consumer, calls);
    repo.write(source, shared);
    let original = tree().await;
    repo.write(source, &shared.replace('1', "2"));
    let boundary = tree().await;
    repo.write(consumer, &calls.replace('1', "2"));
    let mixed = tree().await;
    repo.write(consumer, "");
    let task = "//apps/kuru-tui:test";
    assert_eq!(
        select_for(&original, &boundary, task, "ok", 0).await,
        [format!("run {task} -- -- indirect")]
    );
    assert_eq!(
        select_for(&original, &mixed, task, "ok", 0).await,
        [format!("run {task} -- -- indirect unrelated")]
    );
    // The local helper has no local test. Its owner still runs in full.
    assert_eq!(select(&original, &mixed, "ok", 0).await, [full]);

    // A separate test edit must not mask a change within a declaration.
    // An ordinary free helper is unrelated to the same word after a dot.
    let definitions = r#"pub enum Choice {
    Keep,
    Pause,
    Retry,
    Skip,
    Cancel,
    Replace,
}
struct Page {
    size: u32,
}
const DEFAULT_SIZE: u32 =
    80;
fn contains() -> bool { false }
#[test]
fn plain() { assert!(contains()); }
#[test]
fn receiver() { assert!("abc".contains("ab")); }
#[test]
fn inspect() { check(Choice::Keep); }
#[test]
fn layout() { check(Page { size: 1 }); }
#[test]
fn width() { check(DEFAULT_SIZE); }
#[test]
fn edited_case() { check(5); }
"#;
    repo.write(source, definitions);
    repo.write(
        consumer,
        "#[test]\nfn render() { show(kuru_core::Choice::Keep); }\n",
    );
    let before = tree().await;
    repo.write(source, &definitions.replace("false", "true"));
    let helper = tree().await;
    assert_eq!(
        select(&before, &helper, "ok", 0).await,
        [format!("{full} -- -- plain")]
    );
    repo.write(
        source,
        &definitions
            .replace("Replace,", "Update,")
            .replace("size: u32", "size: u64")
            .replace("80;", "96;")
            .replace("check(5)", "check(6)"),
    );
    let after = tree().await;
    assert_eq!(
        select(&before, &after, "ok", 0).await,
        [format!("{full} -- -- edited_case inspect layout width")]
    );
    assert_eq!(
        select_for(&before, &after, task, "ok", 0).await,
        [format!("run {task} -- -- render")]
    );

    // A direct use in one test can mask an omitted callback in an unchanged
    // test. Follow both local and qualified function paths, even through helpers.
    let callbacks = r##"pub fn decode(value: usize) -> Option<usize> { Some(value + 1) }
fn run_batch() { values.iter().filter_map(decode); }
#[test]
fn direct_case() { decode(0); }
#[test]
fn batch_case() {
    let script = r#"if ($run) {
    work
} else {
    wait
}"#;
    run_batch();
}
#[test]
fn unrelated_case() { let decode = 2; check(decode); }
"##;
    let upstream = r#"fn consume() { value.and_then(kuru_core::decode); }
#[tokio::test]
async fn inferred() { consume(); }
#[test]
fn local() { check(1); }
"#;
    repo.write(source, callbacks);
    repo.write(consumer, upstream);
    let before = tree().await;
    repo.write(source, &callbacks.replace("value + 1", "value + 2"));
    repo.write(consumer, &upstream.replace("check(1)", "check(2)"));
    let after = tree().await;
    assert_eq!(
        select(&before, &after, "ok", 0).await,
        [format!("{full} -- -- batch_case direct_case")]
    );
    assert_eq!(
        select_for(&before, &after, task, "ok", 0).await,
        [format!("run {task} -- -- inferred local")]
    );

    // Each integration target has its own HTTP handlers. A changed test
    // in the same PR can hide the loss of another handler's callers.
    let handler = r#"async fn complete() { reply(1); }
impl Server {
    fn start() { router.route("/reply", post(complete)); }
}
#[test]
fn through_handler() { Server::start(); }
#[test]
fn independent() { check(1); }
#[test]
fn also_changed() { check(2); }
"#;
    let path = "packages/kuru-core/tests/first.rs";
    repo.write(path, handler);
    repo.write(
        "packages/kuru-core/tests/second.rs",
        &handler
            .replace("through_handler", "through_other_handler")
            .replace("also_changed", "not_changed"),
    );
    let before = tree().await;
    let changed = handler.replace("reply(1)", "reply(3)");
    repo.write(path, &changed);
    let only_handler = tree().await;
    // An empty package filter still calls for a full pass.
    assert_eq!(select(&before, &only_handler, "ok", 0).await, [full]);
    repo.write(path, &changed.replace("check(2)", "check(4)"));
    let after = tree().await;
    assert_eq!(
        select(&before, &after, "ok", 0).await,
        [format!("{full} -- -- also_changed through_handler")]
    );

    // An inner function has no external callers, including qualified
    // calls with the same spelling. Its parent can still have callers,
    // even with a second helper() in src/helper.rs above.
    let private = r#"pub fn unpack() { check(1); }
fn helper() {
    fn query() {
        fn decode() { unpack(); }
        decode();
    }
    query();
}
#[test]
fn through_helper() { helper(); }
#[test]
fn unrelated() { sqlx::query("select 1"); }
#[test]
fn direct() { check(2); }
"#;
    let client = r#"#[test]
fn client_case() {
    fn query() { kuru_core::unpack(); }
    query();
}
#[test]
fn client_sql() { sqlx::query("select 1"); }
"#;
    repo.write(source, private);
    repo.write(consumer, client);
    let before = tree().await;
    let changed = private.replace("check(2)", "check(3)");
    repo.write(source, &changed.replace("check(1)", "check(4)"));
    let dependency = tree().await;
    let expected = format!("{full} -- -- direct through_helper");
    assert_eq!(
        select(&before, &dependency, "ok", 0).await,
        [expected.as_str()]
    );
    assert_eq!(
        select_for(&before, &dependency, task, "ok", 0).await,
        [format!("run {task} -- -- client_case")]
    );
    repo.write(
        source,
        &changed.replace("decode() { unpack();", "decode() { check(5);"),
    );
    let nested = tree().await;
    assert_eq!(select(&before, &nested, "ok", 0).await, [expected]);

    // A bare function name and a method share a spelling. A changed
    // test must not hide other callers of either declaration.
    let collisions = r#"pub fn unpack() { check(1); }
impl Reader {
    fn unpack(
        &self,
    ) { check(2); }
}
fn through_path() { crate::unpack(); }
#[test]
fn free_case() { through_path(); }
#[test]
fn bare_case() { unpack(); }
#[test]
fn qualified_case() { Reader::unpack(&reader); }
#[test]
fn method_case() { reader.unpack(); }
#[test]
fn edited_case() { check(3); }
#[test]
fn other_case() { check(4); }
"#;
    let client = "#[test]\nfn external_case() { kuru_core::unpack(); }\n#[test]\nfn nearby() { check(5); }\n";
    repo.write(source, collisions);
    repo.write(consumer, client);
    let before = tree().await;
    let mixed = collisions.replace("check(3)", "check(6)");
    repo.write(source, &mixed.replace("check(1)", "check(7)"));
    repo.write(consumer, &client.replace("check(5)", "check(8)"));
    let free = tree().await;
    assert_eq!(
        select(&before, &free, "ok", 0).await,
        [format!(
            "{full} -- -- bare_case edited_case free_case qualified_case"
        )]
    );
    assert_eq!(
        select_for(&before, &free, task, "ok", 0).await,
        [format!("run {task} -- -- external_case nearby")]
    );
    repo.write(source, &mixed.replace("check(2)", "check(9)"));
    let method = tree().await;
    assert_eq!(
        select(&before, &method, "ok", 0).await,
        [format!(
            "{full} -- -- edited_case free_case method_case qualified_case"
        )]
    );
    // Simultaneous edits require both call paths, as does uncertainty
    // about whether an indented declaration has a receiver.
    let all = format!("{full} -- -- bare_case edited_case free_case method_case qualified_case");
    repo.write(
        source,
        &mixed
            .replace("check(1)", "check(7)")
            .replace("check(2)", "check(9)"),
    );
    let both = tree().await;
    assert_eq!(select(&before, &both, "ok", 0).await, [all.as_str()]);
    repo.write(source, &mixed.replace("&self,", "value: usize,"));
    let unknown = tree().await;
    assert_eq!(select(&before, &unknown, "ok", 0).await, [all]);

    // Forwarders can repeat an explicit receiver name across several
    // impls. Without type resolution we must follow all those callers.
    let shared = r#"impl First {
    fn forward(
        &self,
    ) { self.inner.forward(); }
}
impl Second {
    fn forward(&self) { check(1); }
}
#[test]
fn direct() { first.forward(); }
#[test]
fn sibling() { second.forward(); }
#[test]
fn unrelated() { check(3); }
"#;
    repo.write(source, shared);
    let before = tree().await;
    repo.write(source, &shared.replace("check(1)", "check(2)"));
    let methods = tree().await;
    assert_eq!(
        select(&before, &methods, "ok", 0).await,
        [format!("{full} -- -- direct sibling")]
    );
    // A same-named associated function is still ambiguous.
    repo.write(source, &shared.replace("&self,", "value: usize,"));
    let mixed = tree().await;
    assert_eq!(select(&before, &mixed, "ok", 0).await, [full]);

    // A free function and two methods can share a name. Editing a test as
    // well must not hide direct checks of the method or its local caller.
    let mixed = r#"fn snapshot() { check(1); }
impl Store {
    pub(crate) fn snapshot(&self) { check(2); }
    fn inspect_record(&self) { self.snapshot(); }
    fn read_other(&self) { itself.snapshot(); }
}
impl Reader {
    fn snapshot(&self) { check(3); }
}
#[test]
fn other_receiver() { observer.read_other(); }
#[test]
fn via_store() { observer.inspect_record(); }
#[test]
fn free_record() { snapshot(); }
#[test]
fn edited() { check(4); }
#[test]
fn unrelated() { check(5); }
#[cfg(test)]
mod tests;
"#;
    let store = "packages/kuru-core/src/store.rs";
    repo.write(source, "mod store;\n");
    repo.write(
        "packages/kuru-core/src/store/tests.rs",
        "#[test]\nfn child_direct() { store.snapshot(); }\n#[test]\nfn child_forwarded() { store.inspect_record(); }\n",
    );
    repo.write(
        "packages/kuru-core/src/records.rs",
        "#[test]\nfn live_record() { observer.snapshot(); }\n",
    );
    repo.write(
        "packages/kuru-core/src/other/tests.rs",
        "#[test]\nfn outside_record() { observer.snapshot(); }\n",
    );
    repo.write(store, mixed);
    let before = tree().await;
    let changed = mixed.replace("check(2)", "check(6)");
    repo.write(store, &changed);
    let ambiguous = tree().await;
    assert_eq!(select(&before, &ambiguous, "ok", 0).await, [full]);
    repo.write(store, &changed.replace("check(4)", "check(7)"));
    let both = tree().await;
    assert_eq!(
        select(&before, &both, "ok", 0).await,
        [format!(
            "{full} -- -- child_direct child_forwarded edited live_record via_store"
        )]
    );
    repo.write(store, "");
    repo.write("packages/kuru-core/src/store/tests.rs", "");

    // Equal free-function names stop the ordinary trace. A test naming
    // the edited sibling can still widen a partial selection.
    let samples = "packages/kuru-core/src/corpus/holdout.rs";
    let controls = "packages/kuru-core/src/corpus/control/mod.rs";
    let builder = "pub(super) fn examples() { check(1); }\n";
    repo.write(samples, builder);
    repo.write(controls, builder);
    repo.write(
        "packages/kuru-core/src/corpus/tests.rs",
        r#"#[test]
fn holdout_case() { consume(&holdout::examples()[..1]); }
#[test]
fn control_case() { super::control::examples(); }
#[test]
fn other_cases() { fallback::examples(); receiver.examples(); examples(); }
#[test]
fn nested_cases() { other::holdout::examples(); use_data(Data { holdouts:examples() }); }
"#,
    );
    repo.write(
        "packages/kuru-core/src/mirror/tests.rs",
        "#[test]\nfn different_directory() { holdout::examples(); }\n",
    );
    let before = tree().await;
    repo.write(samples, &builder.replace("check(1)", "check(2)"));
    assert_eq!(select(&before, &tree().await, "ok", 0).await, [full]);
    repo.write(source, "#[test]\nfn also_edited() {}\n");
    assert_eq!(
        select(&before, &tree().await, "ok", 0).await,
        [format!("{full} -- -- also_edited holdout_case")]
    );
    repo.write(controls, &builder.replace("check(1)", "check(3)"));
    assert_eq!(
        select(&before, &tree().await, "ok", 0).await,
        [format!(
            "{full} -- -- also_edited control_case holdout_case"
        )]
    );

    // A private test helper's status words are local to its module.
    // A public helper returning the same word can still reach siblings.
    repo.write(source, "#[cfg(test)]\nmod samples;\nmod samples_extra;\n");
    repo.write(
        "packages/kuru-core/src/samples.rs",
        "mod report;\nmod tests;\n#[test]\nfn reads_old() { check(\"waiting\"); }\n",
    );
    repo.write(
        "packages/kuru-core/src/samples/tests.rs",
        "#[test]\nfn reads_new() { check(\"pending · task\"); }\n",
    );
    repo.write(
        "packages/kuru-core/src/samples_extra.rs",
        "#[test]\nfn other_module() { check(\"waiting\"); check(\"pending\"); }\n#[test]\nfn common_word() { check(\"shared\"); }\n",
    );
    let report = "packages/kuru-core/src/samples/report.rs";
    let words = r#"fn phase(active: bool) {
    match active {
        true => "shared",
        false => "waiting",
    }
}
pub(crate) fn status(active: bool) {
    match active {
        true => "shared",
        false => "paused",
    }
}
#[test]
fn edited_report() { check(1); }
"#;
    repo.write(report, words);
    let before = tree().await;
    let new_words = words
        .replace("waiting", "pending")
        .replace("paused", "paused_once");
    repo.write(report, &new_words);
    assert_eq!(select(&before, &tree().await, "ok", 0).await, [full]);
    repo.write(report, &new_words.replace("check(1)", "check(2)"));
    assert_eq!(
        select(&before, &tree().await, "ok", 0).await,
        [format!(
            "{full} -- -- common_word edited_report reads_new reads_old"
        )]
    );
    // A change to the module declaration keeps the wider search.
    repo.write(source, "mod samples;\nmod samples_extra;\n");
    assert_eq!(
        select(&before, &tree().await, "ok", 0).await,
        [format!(
            "{full} -- -- common_word edited_report other_module reads_new reads_old"
        )]
    );

    // A subprocess test drives a command by argv, without naming its
    // implementation. A different variant uses the same dispatcher.
    let routes = r#"fn dispatch(mode: FileCommand) {
    match mode {
        FileCommand::ReadBack {
            path
        } => {
            kuru_core::unpack();
        }
        FileCommand::List => list(),
    }
}
fn via_process() { cmd.args(["file", "read-back"]); }
#[test]
fn real_client() { via_process(); }
#[test]
fn neighbor() { cmd.args(["file", "list"]); }
#[test]
fn plain_text() { print("file", "read-back"); }
#[test]
fn touched() { check(2); }
"#;
    repo.write(source, collisions);
    repo.write(consumer, routes);
    let before = tree().await;
    repo.write(source, &collisions.replace("check(1)", "check(7)"));
    repo.write(consumer, &routes.replace("check(2)", "check(3)"));
    let after = tree().await;
    assert_eq!(
        select_for(&before, &after, task, "ok", 0).await,
        [format!("run {task} -- -- real_client touched")]
    );

    // The client is driven through a terminal, with no Rust reference
    // to its catalog. Suggestions depend on all entries, even when the
    // assertion only names an unchanged sibling.
    let catalog = r#"pub(crate) const MENU: &[(&str, &str)] = &[
    ("/list", "List all entries"),
    ("/open", "Open the file"),
];
const SEPARATE: &str = "Unrelated command";
#[test]
fn before_text() { expect("Open the file"); }
#[test]
fn after_text() { expect("Open the item"); }
#[test]
fn adjacent() { expect("List all entries"); }
#[test]
fn keypress() { send(b"/list"); }
fn navigate() { terminal.command("/open", None); }
#[test]
fn indirect_key() { navigate(); }
fn check_display() { expect("Open the file"); }
#[test]
fn indirect_old() { check_display(); }
#[test]
fn nested_reader() {
    fn submit() { send("/list"); }
    submit();
}
#[test]
fn other_label() { expect("Unrelated command"); }
#[test]
fn partial() { expect("Open the"); }
#[test]
fn touched() { check(3); }
"#;
    repo.write(
        "apps/kuru-tui/tests/other_menu.rs",
        "fn navigate() { send(\"/close\"); }\n#[test]\nfn separate_menu() { navigate(); }\n",
    );
    repo.write(consumer, catalog);
    let before = tree().await;
    let updated = catalog.replacen("Open the file", "Open the item", 1);
    repo.write(consumer, &updated);
    // Literal hints alone must not shrink an existing full-owner fallback.
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!("run {task}")]
    );
    repo.write(consumer, &updated.replace("check(3)", "check(4)"));
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!(
            "run {task} -- -- adjacent after_text before_text indirect_key indirect_old keypress nested_reader touched"
        )]
    );

    // A subprocess test can observe a heading without naming its renderer.
    // Match the actual changed lines, including a multi-line alternative.
    let renderer = "apps/kuru-tui/src/panel.rs";
    let panel = r#"fn heading(empty: bool) {
    draw("Another section");
    draw(if empty {
        "Start a session"
    } else {
        "Saved sessions"
    });
}
"#;
    let readers = r#"#[test]
fn old_heading() { expect("Saved sessions"); }
fn check_heading() { expect("Recent sessions"); }
#[test]
fn new_heading() { check_heading(); }
#[test]
fn neighbor() { expect("Start a session"); }
#[test]
fn unchanged() { expect("Another section"); }
#[test]
fn incomplete() { expect("Recent"); }
#[test]
fn touched() { check(1); }
"#;
    repo.write(renderer, panel);
    repo.write(consumer, readers);
    let before = tree().await;
    repo.write(
        renderer,
        &panel.replace("Saved sessions", "Recent sessions"),
    );
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!("run {task}")]
    );
    repo.write(consumer, &readers.replace("check(1)", "check(2)"));
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!("run {task} -- -- new_heading old_heading touched")]
    );

    // A native test sees only the assembled status line. The same label
    // can move or disappear without changing any Rust references.
    let captions = r#"fn caption(running: bool, path: &str) -> String {
    let label = match running {
        true => "open",
        false => "dormant",
    };
    format!("{label} - {path}")
}
#[test]
fn left() { assert_row("open · task"); }
#[test]
fn center() { assert_row("another | open | task"); }
#[test]
fn old_word() { assert_row("dormant"); }
#[test]
fn new_word() { assert_row("closed"); }
#[test]
fn substring() { assert_row("reopen · task"); }
#[test]
fn phrase() { assert_row("open file"); }
#[test]
fn touched() { check(3); }
"#;
    repo.write(consumer, captions);
    let before = tree().await;
    let update = captions
        .replace("{label} - {path}", "{path} | {label}")
        .replace("=> \"dormant\"", "=> \"closed\"");
    repo.write(consumer, &update);
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!("run {task}")]
    );
    repo.write(consumer, &update.replace("check(3)", "check(4)"));
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!(
            "run {task} -- -- center left new_word old_word touched"
        )]
    );

    // A count can be asserted in another terminal field, with no source
    // reference to the formatter. Preserve old and new alternatives.
    let counts = r#"fn summary(total: usize) -> String {
    let unit = if total == 1 { "item" } else { "items" };
    format!("{total} {unit}")
}
#[test]
fn single() { assert_row("1 item"); }
fn fixture() { wait_for("2 items"); }
#[test]
fn indirect() { fixture(); }
#[test]
fn same_noun() { store_key("item"); }
#[test]
fn plural() { assert_row("list · 12 items"); }
#[test]
fn prior_spelling() { assert_row("1 items"); }
#[test]
fn changed_label() { assert_row("1 entry | info"); }
#[test]
fn larger_word() { assert_row("1 entries_extra"); }
#[test]
fn prose() { assert_row("found 3 items"); }
#[test]
fn unrelated() { assert_row("1 task"); }
#[test]
fn touched() { check(0); }
"#;
    repo.write(
        "apps/kuru-tui/tests/unrelated.rs",
        "fn fixture() { wait_for(\"2 tasks\"); }\n#[test]\nfn other_fixture() { fixture(); }\n",
    );
    repo.write(consumer, counts);
    let before = tree().await;
    let after = counts
        .replacen("\"item\"", "\"entry\"", 1)
        .replace("\"items\"", "\"entries\"")
        .replace("check(0)", "check(1)");
    repo.write(consumer, &after);
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!(
            "run {task} -- -- changed_label indirect plural prior_spelling single touched"
        )]
    );

    // A derive can assemble a command from nested types. The audit calls
    // the outer type alone, without a direct use of either inner enum.
    let fields = r#"enum Leaf {
    Choose {
        /// Earlier help
        item: String,
    },
}
pub enum Actions {
    Route {
        leaf: crate::options::Leaf,
    },
}
pub struct Interface {
    pub(crate) choice: Option<Box<Actions>>,
}
struct Unrelated {
    // leaf: Leaf,
    id: String,
}
fn build_tree() { Interface::command(); }
#[test]
fn audit_all() { build_tree(); }
#[test]
fn sibling() { Unrelated::command(); }
#[test]
fn unrelated_access() { Actions::show_other(); }
#[test]
fn edited() { check(1); }
"#;
    repo.write(consumer, fields);
    let before = tree().await;
    let revised = fields.replace("Earlier help", "Corrected help");
    repo.write(consumer, &revised);
    // A match through fields alone cannot displace the full fallback.
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!("run {task}")]
    );
    repo.write(consumer, &revised.replace("check(1)", "check(2)"));
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!("run {task} -- -- audit_all edited")]
    );

    // An exported field type can reach an otherwise unchanged dependent.
    let (leaf, root) = fields.split_once("pub enum Actions").unwrap();
    let dependency = format!("pub {leaf}");
    repo.write(source, &dependency);
    repo.write(
        consumer,
        &format!(
            "pub enum Actions{}",
            root.replace("crate::options", "kuru_core")
        ),
    );
    let before = tree().await;
    repo.write(source, &dependency.replace("Earlier help", "Updated help"));
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!("run {task} -- -- audit_all")]
    );

    // A fake process can observe the request without calling the function
    // that sends it. Only the exact method in the wire assertion is a link.
    let wire = r#"fn send_frame() {
    send("items/read", json!({"limit":1}));
    send("initialize", json!({}));
}
#[test]
fn local_peer() { check(json!({"method":"items/read"})); }
#[test]
fn plain_string() { print("items/read"); }
#[test]
fn edited() { check(3); }
"#;
    let peer = r#"#[test]
fn old_request() { check(json!({"method": "items/read"})); }
#[test]
fn new_request() { check(json!({"method":"items/get"})); }
#[test]
fn handshake() { check(json!({"method":"initialize"})); }
#[test]
fn same_prefix() { check(json!({"method":"items/reader"})); }
#[test]
fn same_value() { check(json!({"name": "items/get"})); }
"#;
    repo.write(source, wire);
    repo.write(consumer, peer);
    let before = tree().await;
    let renamed = wire.replace("items/read\", json!", "items/get\", json!");
    repo.write(source, &renamed);
    let after = tree().await;
    assert_eq!(select(&before, &after, "ok", 0).await, [full]);
    assert_eq!(
        select_for(&before, &after, task, "ok", 0).await,
        [format!("run {task} -- -- new_request old_request")]
    );
    let payload = renamed
        .replace("json!({})", "json!({\"fields\":[]})")
        .replace("check(3)", "check(4)");
    repo.write(source, &payload);
    let changed = tree().await;
    assert_eq!(
        select(&before, &changed, "ok", 0).await,
        [format!("{full} -- -- edited local_peer")]
    );
    assert_eq!(
        select_for(&before, &changed, task, "ok", 0).await,
        [format!(
            "run {task} -- -- handshake new_request old_request"
        )]
    );

    // Some tests inspect the source tree as data. A fixture path alone
    // does not make a test an inspection of the Rust sources.
    let inspect = r#"#[test]
fn source_contract() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    check_tree(root.join("src"));
}
#[test]
fn reads_a_fixture() {
    read(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/example.json"));
}
fn inspect_workspace() {
    fn first() {}
    fn collect(dir: &Path) {
        if dir.is_dir() {
            first();
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for group in ["apps", "packages"] {
        collect(root.join(group).join("src"));
    }
}
fn walk() { inspect_workspace(); }
#[test]
fn reader() { walk(); }
fn read_sample() {
    read(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/example.json"));
}
#[test]
fn sample() { read_sample(); }
#[test]
fn changed_again() { check(1); }
fn dormant() { check(2); }
"#;
    repo.write(source, inspect);
    let before = tree().await;
    repo.write(source, &inspect.replace("check(1)", "check(7)"));
    let after = tree().await;
    assert_eq!(
        select(&before, &after, "ok", 0).await,
        [format!("{full} -- -- changed_again reader source_contract")]
    );
    repo.write(source, &inspect.replace("check(2)", "check(3)"));
    let unknown = tree().await;
    assert_eq!(select(&before, &unknown, "ok", 0).await, [full]);

    // A package inspecting sources can observe a change to another app
    // without importing it. Keep package-only inspections local.
    repo.write("apps/kuru-tui/src/lib.rs", "fn app() { check(1); }");
    assert_eq!(
        select(&unknown, &tree().await, "ok", 0).await,
        [format!("{full} -- -- reader")]
    );

    // A snapshot augments real Rust matches with its complete reader.
    // A second reader, a missing reader or a new file keeps the full run.
    let snapshot = "packages/kuru-core/src/protocol/shape.txt";
    let module = "packages/kuru-core/src/protocol/contract_tests.rs";
    let reader = r#"fn fixture() {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/protocol/shape.txt");
}
#[test]
fn matches_fixture() { fixture(); }
#[tokio::test]
async fn sibling() {}
"#;
    repo.write(source, old);
    repo.write(module, reader);
    let missing = tree().await;
    repo.write(snapshot, "original");
    let before = tree().await;
    repo.write(snapshot, "revised");
    assert_eq!(select(&before, &tree().await, "ok", 0).await, [full]);
    repo.write(source, &old.replace("false", "true"));
    let after = tree().await;
    assert_eq!(
        select(&before, &after, "ok", 0).await,
        [format!("{full} -- -- changed matches_fixture sibling")]
    );
    assert_eq!(select(&missing, &after, "ok", 0).await, [full]);
    repo.write(module, &reader.replace("shape.txt", "elsewhere.txt"));
    assert_eq!(select(&before, &tree().await, "ok", 0).await, [full]);
    repo.write(module, reader);
    repo.write("packages/kuru-core/src/other_tests.rs", reader);
    assert_eq!(select(&before, &tree().await, "ok", 0).await, [full]);
    repo.write("packages/kuru-core/src/protocol/other\nname.txt", "extra");
    assert_eq!(select(&before, &tree().await, "ok", 0).await, [full]);

    // A second start() hides the caller even across the test-file pass.
    let task = "//packages/kuru-platform:test";
    let constructor = "packages/kuru-platform/tests/support/peer.rs";
    let implementation = "impl Peer {\n    fn start() { listen(1); }\n}\n";
    repo.write(constructor, implementation);
    let tests = "packages/kuru-platform/tests/client.rs";
    let clients = r#"impl Other {
    fn start() { listen(2); }
}
impl Pair {
    fn start() { Peer::start(); }
}
#[test]
fn uses_peer() { Pair::start(); }
#[test]
fn independent() { Other::start(); }
#[test]
fn changed() { check(1); }
"#;
    repo.write(tests, clients);
    let before = tree().await;
    repo.write(
        constructor,
        &implementation.replace("listen(1)", "listen(3)"),
    );
    repo.write(tests, &clients.replace("check(1)", "check(2)"));
    let after = tree().await;
    assert_eq!(
        select_for(&before, &after, task, "ok", 0).await,
        [format!("run {task} -- -- changed uses_peer")]
    );

    // A test binary dispatches to another mode and passes the helper as
    // a function value. Only that case and the other binary's own users
    // should observe edits to their respective support code.
    repo.write(
        "packages/kuru-platform/Cargo.toml",
        "[[bin]]\nname = \"fixture-one\"\npath = \"tests/one.rs\"\n\
         [[bin]]\npath = \"tests/two.rs\"\nname = \"fixture-two\"\n",
    );
    let support = "packages/kuru-platform/src/lib.rs";
    let helpers = "pub fn inspect_native() { check(1); }\npub fn launch_native() { check(2); }\n";
    repo.write(support, helpers);
    repo.write(
        "packages/kuru-platform/tests/two.rs",
        "fn main() { lib::launch_native(); }\n",
    );
    repo.write(
        "packages/kuru-platform/tests/one.rs",
        r#"fn main() {
    match arg {
        "parent" => {
            launch("child");
        }
        "child" => {
            catch_unwind(
                lib::inspect_native,
            );
        }
        "other" => {}
    }
}
"#,
    );
    let calls = r#"#[test]
fn dispatched() { launch(env!("CARGO_BIN_EXE_fixture-one"), "parent"); }
#[test]
fn unrelated() { launch(env!("CARGO_BIN_EXE_fixture-one"), "other"); }
#[test]
fn second() { launch(env!("CARGO_BIN_EXE_fixture-two")); }
#[test]
fn changed() { check(1); }
"#;
    repo.write(tests, calls);
    let before = tree().await;
    repo.write(tests, &calls.replace("check(1)", "check(2)"));
    for (from, expected) in [("check(1)", "dispatched"), ("check(2)", "second")] {
        repo.write(support, &helpers.replace(from, "check(3)"));
        let after = tree().await;
        assert_eq!(
            select_for(&before, &after, task, "ok", 0).await,
            [format!("run {task} -- -- changed {expected}")]
        );
    }
    repo.write(support, helpers);
    repo.write(
        "packages/kuru-platform/tests/two.rs",
        "fn main() { start(); }\n",
    );
    let after = tree().await;
    assert_eq!(
        select_for(&before, &after, task, "ok", 0).await,
        [format!("run {task} -- -- changed second")]
    );

    // An unchanged integration target calls the public entry point through
    // its own helpers. Other targets reuse both the entry and helper names.
    let library = "pub fn draw() { panel(); }\nfn panel() { check(1); }\n";
    repo.write(support, library);
    repo.write(
        "packages/kuru-platform/src/inner.rs",
        "pub(super) fn draw() {}\n",
    );
    repo.write(
        "packages/kuru-platform/tests/visual.rs",
        r#"use kuru_platform::draw;
fn render() { terminal.draw(|_| draw()); }
fn snapshot() { render(); }
#[test]
fn via_helpers() { snapshot(); }
#[test]
fn direct() { draw(); }
#[test]
fn receiver_only() { terminal.draw(); }
"#,
    );
    repo.write(
        "packages/kuru-platform/tests/plain.rs",
        r#"fn draw() {}
fn render() { draw(); }
fn snapshot() { render(); }
#[test]
fn unrelated() { snapshot(); }
"#,
    );
    let before = tree().await;
    let revised = library.replace("check(1)", "check(2)");
    repo.write(support, &revised);
    let full_owner = tree().await;
    assert_eq!(
        select_for(&before, &full_owner, task, "ok", 0).await,
        [format!("run {task}")]
    );
    repo.write(support, &format!("{revised}#[test]\nfn anchor() {{}}\n"));
    let after = tree().await;
    assert_eq!(
        select_for(&before, &after, task, "ok", 0).await,
        [format!("run {task} -- -- anchor direct via_helpers")]
    );

    // An edited type reaches a method and a bare helper. The next file
    // changes too, but its same-named helpers never read that type.
    let settings = "struct Settings {\n    limit: u16,\n}\n";
    let probe = "packages/kuru-platform/src/probe.rs";
    let other = "packages/kuru-platform/src/other.rs";
    let fixture = r#"impl Fixture {
    fn run(&self) { check(Settings::default()); }
}
fn observe() { fixture.run(); }
#[test]
fn through_probe() { observe(); }
#[test]
fn qualified_other() { other::observe(); }
"#;
    let sibling = fixture
        .replace("Settings", "Other")
        .replace("through_probe", "through_other")
        .replace("qualified_other", "qualified_sibling");
    repo.write(support, settings);
    repo.write(probe, fixture);
    repo.write(other, &sibling);
    let before = tree().await;
    repo.write(support, &settings.replace("u16", "u32"));
    repo.write(probe, &format!("// Updated probe\n{fixture}"));
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!("run {task}")]
    );
    repo.write(other, &format!("{sibling}#[test]\nfn added_case() {{}}\n"));
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!("run {task} -- -- added_case through_probe")]
    );

    // Integration modules share a helper name. Only the explicit import
    // of the edited module can start a trace through the caller's file.
    let sender = "packages/kuru-platform/tests/support/sender.rs";
    let helper = "pub(super) async fn transmit() { check(1); }\n";
    repo.write(sender, helper);
    repo.write("packages/kuru-platform/tests/support/other.rs", helper);
    repo.write(
        "packages/kuru-platform/tests/support/client.rs",
        r#"use super::super::sender::transmit;
fn relay() { transmit(); }
#[test]
fn imported() { relay(); }
#[test]
fn elsewhere() { peer.transmit(); other::transmit(); }
"#,
    );
    repo.write(
        "packages/kuru-platform/tests/support/another.rs",
        "use super::other::transmit;\n#[test]\nfn wrong_module() { transmit(); }\n",
    );
    repo.write(
        "packages/kuru-platform/tests/support/local.rs",
        r#"#[cfg(not(test))]
use super::sender::transmit;
fn transmit() {}
#[test]
fn shadowed() { transmit(); }
"#,
    );
    let before = tree().await;
    let revised = helper.replace("check(1)", "check(2)");
    repo.write(sender, &revised);
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!("run {task}")]
    );
    repo.write(sender, &format!("{revised}#[test]\nfn pivot() {{}}\n"));
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!("run {task} -- -- imported pivot")]
    );
    repo.write("packages/kuru-platform/tests/nested/sender/mod.rs", helper);
    assert_eq!(
        select_for(&before, &tree().await, task, "ok", 0).await,
        [format!("run {task} -- -- pivot")]
    );
}
