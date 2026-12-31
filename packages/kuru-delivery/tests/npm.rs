#![cfg(test)]
#![cfg(feature = "tooling")]

use anyhow::{Context, Result, ensure};
use flate2::read::GzDecoder;
use kuru_delivery::{
    archive,
    npm::package,
    release::{self, Version},
    shell_support,
    targets::CATALOG,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const NAME: &str = "@replygirl/kuru";
const VERSION: Version = Version([1, 2, 3]);
const NATIVE: &str = r#"#!/bin/sh
if [ "$1" = "signal" ]; then kill -TERM "$$"; exit 13; fi
printf '%s\n' "$@"
cat
printf 'native diagnostic\n' >&2
exit 19
"#;

fn candidate(root: &Path) -> Result<PathBuf> {
    let dist = root.join("dist");
    let generated = root.join("generated");
    fs::create_dir(&dist)?;
    for name in shell_support::NAMES {
        let path = generated.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, format!("fixture {name}"))?;
    }
    let binary = root.join("binary");
    for target in CATALOG {
        fs::write(&binary, format!("{NATIVE}# {}\n", target.triple))?;
        kuru_platform::fs::make_executable(&fs::File::open(&binary)?)?;
        archive::package(&binary, target.triple, "1.2.3", &dist)?;
        shell_support::package(&generated, target.triple, "1.2.3", &dist)?;
    }
    release::assets(&dist, VERSION)?;
    Ok(dist)
}

fn unpack(path: &Path) -> Result<(Value, String, Vec<u8>)> {
    let file = fs::File::open(path)?;
    let mut archive = tar::Archive::new(GzDecoder::new(file));
    let mut entries = BTreeMap::new();
    for entry in archive.entries()? {
        let mut entry = entry?;
        ensure!(entry.header().entry_type().is_file());
        let name = entry.path()?.to_str().context("invalid member")?.to_owned();
        let mut content = Vec::new();
        entry.read_to_end(&mut content)?;
        ensure!(
            entries
                .insert(name, (entry.header().mode()?, content))
                .is_none()
        );
    }
    assert_eq!(entries.len(), 3);
    let (mode, manifest) = entries.remove("package/package.json").unwrap();
    assert_eq!(mode, 0o644);
    let manifest: Value = serde_json::from_slice(&manifest)?;
    assert_eq!(manifest["version"], VERSION.to_string());
    assert!(manifest.get("scripts").is_none());
    let (mode, license) = entries.remove("package/LICENSE").unwrap();
    assert_eq!(mode, 0o644);
    assert_eq!(license, include_bytes!("../../../LICENSE"));
    let (path, (mode, payload)) = entries.pop_first().unwrap();
    assert_eq!(mode, 0o755);
    Ok((manifest, path, payload))
}

#[test]
fn packages_pin_the_exact_release_images_by_name() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dist = candidate(root.path())?;
    let output = root.path().join("packed");
    package::assemble(&dist, VERSION, &output)?;
    assert_eq!(fs::read_dir(&output)?.count(), 6);
    let reload = root.path().join("retry");
    package::assemble(&dist, VERSION, &reload)?;
    for entry in fs::read_dir(&output)? {
        let entry = entry?;
        assert_eq!(
            fs::read(entry.path())?,
            fs::read(reload.join(entry.file_name()))?
        );
    }
    let (wrapper, entry, launcher) = unpack(&output.join("kuru-1.2.3.tgz"))?;
    assert_eq!(wrapper["name"], NAME);
    assert_eq!(entry, "package/kuru.cjs");
    assert_eq!(wrapper["bin"], json!({"kuru":"kuru.cjs"}));
    assert_eq!(launcher, include_bytes!("../support/npm/kuru.cjs"));
    assert_eq!(
        wrapper["optionalDependencies"].as_object().unwrap().len(),
        5
    );
    for id in [
        "darwin-arm64",
        "linux-arm64",
        "linux-x64",
        "win32-arm64",
        "win32-x64",
    ] {
        let (os, cpu) = id.split_once('-').unwrap();
        let target = kuru_delivery::targets::find(wrapper["kuruTargets"][id].as_str().unwrap())?;
        let name = format!("{NAME}-{id}");
        assert_eq!(wrapper["optionalDependencies"][&name], wrapper["version"]);
        let (manifest, entry, payload) = unpack(&output.join(format!("kuru-{id}-{VERSION}.tgz")))?;
        assert_eq!(manifest["name"], name);
        assert!(manifest.get("bin").is_none());
        assert_eq!(manifest["os"], json!([os]));
        assert_eq!(manifest["cpu"], json!([cpu]));
        assert_eq!(manifest["kuruTarget"], target.triple);
        if os == "linux" {
            assert_eq!(manifest["libc"], json!(["glibc"]));
        } else {
            assert!(manifest.get("libc").is_none());
        }
        assert_eq!(entry, format!("package/kuru-native/{}", target.executable));
        assert_eq!(payload, format!("{NATIVE}# {}\n", target.triple).as_bytes());
        assert_eq!(manifest["kuruBytes"], payload.len());
    }
    Ok(())
}

#[test]
fn inconsistent_or_published_candidate_leaves_no_new_install() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dist = candidate(root.path())?;
    let output = root.path().join("packed");
    let preserved = output.join("keep");
    fs::create_dir(&output)?;
    fs::write(&preserved, "old")?;
    assert!(package::assemble(&dist, VERSION, &output).is_err());
    assert_eq!(fs::read_to_string(&preserved)?, "old");
    assert_eq!(fs::read_dir(&output)?.count(), 1);
    let output = root.path().join("new");
    let manifest = dist.join("SHA256SUMS");
    let original = fs::read(&manifest)?;
    fs::write(&manifest, "invalid")?;
    assert!(package::assemble(&dist, VERSION, &output).is_err());
    assert!(!output.exists());
    fs::write(&manifest, original)?;
    let core = dist.join(archive::archive_name("1.2.3", CATALOG[0].triple)?);
    fs::write(&core, "replaced")?;
    assert!(package::assemble(&dist, VERSION, &output).is_err());
    assert!(!output.exists());
    fs::remove_file(&core)?;
    assert!(package::assemble(&dist, VERSION, &output).is_err());
    assert!(!output.exists());
    assert_eq!(fs::read_dir(root.path())?.count(), 4);
    Ok(())
}

#[cfg(feature = "test-support")]
#[tokio::test]
async fn native_install_inputs_match_release_packaging_and_refuse_drift() -> Result<()> {
    use package::{NativeInput, assemble_host};

    let root = tempfile::tempdir()?;
    let dist = candidate(root.path())?;
    let complete = root.path().join("complete");
    package::assemble(&dist, VERSION, &complete)?;
    let target = archive::host_target()?;
    let native = root.path().join("native");
    let bytes = assemble_host(NativeInput::Release(&dist), target, VERSION, &native).await?;
    assert_eq!(bytes, format!("{NATIVE}# {target}\n").as_bytes());
    let input = root.path().join("binary");
    fs::write(&input, &bytes)?;
    let local = root.path().join("local");
    assert_eq!(
        assemble_host(NativeInput::Build(&input), target, VERSION, &local).await?,
        bytes
    );
    for pair in [native, local] {
        assert_eq!(fs::read_dir(&pair)?.count(), 2);
        for record in fs::read_dir(&pair)? {
            let entry = record?;
            assert_eq!(
                fs::read(entry.path())?,
                fs::read(complete.join(entry.file_name()))?
            );
        }
    }

    let output = root.path().join("rejected");
    for (wrong_target, version) in [
        ("absent-native-target", VERSION),
        (target, Version([1, 2, 4])),
    ] {
        assert!(
            assemble_host(NativeInput::Release(&dist), wrong_target, version, &output)
                .await
                .is_err()
        );
        assert!(!output.exists());
    }
    let archive = dist.join(archive::archive_name("1.2.3", target)?);
    for changed in [true, false] {
        if changed {
            fs::write(&archive, b"wrong image")?;
        } else {
            fs::remove_file(&archive)?;
        }
        assert!(
            assemble_host(NativeInput::Release(&dist), target, VERSION, &output)
                .await
                .is_err()
        );
        assert!(!output.exists());
    }
    Ok(())
}

#[cfg(unix)]
#[path = "support/npm_registry.rs"]
mod npm_registry;

#[cfg(unix)]
mod clients {
    use super::{npm_registry::Registry, *};
    use kuru_delivery::command::{Command, bounded_output};
    use std::{os::unix::process::ExitStatusExt, process::Stdio, time::Duration};

    fn isolated(root: &Path, program: &Path) -> Command {
        let mut child = Command::new(program);
        child
            .current_dir(root)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", root)
            .env("XDG_CACHE_HOME", root.join("cache"))
            .env("XDG_DATA_HOME", root.join("data"))
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("npm_config_globalconfig", root.join("global.npmrc"))
            .env("npm_config_userconfig", root.join("user.npmrc"))
            .env("npm_config_cache", root.join("npm-cache"))
            .env("npm_config_update_notifier", "false")
            .env("npm_config_fetch_retries", "0")
            .env("NO_UPDATE_NOTIFIER", "1")
            .env("CI", "true")
            .stdin(Stdio::null());
        if let Some(file) = std::env::var_os("LLVM_PROFILE_FILE") {
            child.env("LLVM_PROFILE_FILE", file);
        }
        child
    }

    async fn run(mut command: Command) -> Result<std::process::Output> {
        Ok(bounded_output(&mut command, Duration::from_secs(90), 1024 * 1024).await?)
    }

    async fn install(
        registry: &Registry,
        root: &Path,
        client: &str,
        global: bool,
        platform: &str,
    ) -> Result<PathBuf> {
        fs::create_dir(root)?;
        fs::write(
            root.join("package.json"),
            r#"{"name":"local-fixture","private":true}"#,
        )?;
        let mut cmd = isolated(root, Path::new(client));
        cmd.env("npm_config_registry", &registry.address);
        if client == "npm" {
            cmd.args(["install", "--no-audit", "--no-fund", "--include=optional"]);
            if global {
                cmd.args(["--global", "--prefix"]).arg(root);
            }
        } else {
            cmd.args(["add", "--store-dir"]).arg(root.join("store"));
        }
        // Both a bare install and a stable range must resolve to the launcher.
        cmd.args([
            "--registry",
            &registry.address,
            "--ignore-scripts",
            if global {
                NAME
            } else {
                "@replygirl/kuru@^1.0.0"
            },
        ]);
        let output = run(cmd).await?;
        ensure!(
            output.status.success(),
            "{client} {platform}: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            registry.requests(),
            [
                format!("kuru-{VERSION}.tgz"),
                format!("kuru-{platform}-{VERSION}.tgz")
            ]
        );
        Ok(root.join(if global {
            "bin/kuru"
        } else {
            "node_modules/.bin/kuru"
        }))
    }

    async fn shared_lockfile(registry: &Registry, directory: &Path, wrapper: &Value) -> Result<()> {
        let project = directory.join("local");
        let lock = fs::read(project.join("package-lock.json"))?;
        let parsed: Value = serde_json::from_slice(&lock)?;
        let packages = &parsed["packages"];
        let dependencies = &wrapper["optionalDependencies"];
        assert_eq!(
            packages[format!("node_modules/{NAME}")]["optionalDependencies"],
            *dependencies
        );
        for (name, version) in dependencies.as_object().unwrap() {
            let entry = &packages[format!("node_modules/{name}")];
            let (os, cpu) = name
                .strip_prefix(&format!("{NAME}-"))
                .unwrap()
                .split_once('-')
                .unwrap();
            assert_eq!(entry["version"], *version);
            assert_eq!(entry["optional"], true);
            assert_eq!(entry["os"], json!([os]));
            assert_eq!(entry["cpu"], json!([cpu]));
            if os == "linux" {
                assert_eq!(entry["libc"], json!(["glibc"]));
            }
            assert!(entry["integrity"].as_str().unwrap().starts_with("sha512-"));
        }

        // Each checkout has the same project files and a fresh npm cache.
        // Exercise selection only. Foreign executables never run here.
        let targets = wrapper["kuruTargets"].as_object().unwrap();
        for (platform, libc) in targets
            .keys()
            .map(|id| (id.as_str(), "glibc"))
            .chain([("linux-x64", "musl")])
        {
            let root = directory.join(format!("{platform}-{libc}"));
            fs::create_dir(&root)?;
            fs::copy(project.join("package.json"), root.join("package.json"))?;
            fs::write(root.join("package-lock.json"), &lock)?;
            let (os, cpu) = platform.split_once('-').unwrap();
            let mut cmd = isolated(&root, Path::new("npm"));
            cmd.env("npm_config_registry", &registry.address).args([
                "ci",
                "--no-audit",
                "--no-fund",
                "--ignore-scripts",
                "--include=optional",
                "--os",
                os,
                "--cpu",
                cpu,
                "--libc",
                libc,
            ]);
            let output = run(cmd).await?;
            ensure!(
                output.status.success(),
                "npm ci {platform} {libc}: {} {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(fs::read(root.join("package-lock.json"))?, lock);
            let mut expected = vec![format!("kuru-{VERSION}.tgz")];
            if libc != "musl" {
                expected.push(format!("kuru-{platform}-{VERSION}.tgz"));
            }
            assert_eq!(registry.requests(), expected, "{platform} {libc}");
            let modules = root.join("node_modules");
            assert!(modules.join(NAME).join("kuru.cjs").is_file());
            for id in targets.keys() {
                let path = modules.join(format!("{NAME}-{id}"));
                assert_eq!(
                    path.exists(),
                    id == platform && libc != "musl",
                    "{id} in {root:?}"
                );
            }
        }
        Ok(())
    }

    async fn launch(root: &Path, binary: &Path) -> Result<()> {
        let input = root.join("input");
        fs::write(&input, "on stdin\n")?;
        let mut cmd = isolated(root, binary);
        cmd.args(["a b", "", "one & two | $(echo nope)", "--", "雪"])
            .stdin(fs::File::open(&input)?);
        let output = run(cmd).await?;
        assert_eq!(
            output.status.code(),
            Some(19),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            output.stdout,
            "a b\n\none & two | $(echo nope)\n--\n雪\non stdin\n".as_bytes()
        );
        assert_eq!(output.stderr, b"native diagnostic\n");
        let mut cmd = isolated(root, binary);
        cmd.arg("signal");
        assert_eq!(run(cmd).await?.status.signal(), Some(15));
        Ok(())
    }

    async fn fixture(client: &str) -> Result<()> {
        let root = tempfile::tempdir()?;
        let directory = root.path();
        let packed = directory.join("npm");
        package::assemble(&candidate(directory)?, VERSION, &packed)?;
        let registry = Registry::new(&packed).await?;
        let host = kuru_delivery::targets::host()?;
        let (wrapper, _, _) = unpack(&packed.join("kuru-1.2.3.tgz"))?;
        let targets = wrapper["kuruTargets"].as_object().unwrap();
        let id = targets
            .iter()
            .find(|(_, value)| *value == host.triple)
            .unwrap()
            .0;
        let local = install(&registry, &directory.join("local"), client, false, id).await?;
        let global = if client == "npm" {
            shared_lockfile(&registry, directory, &wrapper).await?;
            Some(install(&registry, &directory.join("global"), client, true, id).await?)
        } else {
            None
        };
        registry.stop().await;
        launch(directory, &local).await?;
        if let Some(global) = global {
            launch(directory, &global).await?;
            let launcher = global.canonicalize()?;
            let mut cmd = isolated(directory, Path::new("node"));
            cmd.args(["-e","Object.defineProperty(process, 'arch', {value:'fixture'}); require(process.argv[1])"]).arg(&launcher);
            let unsupported = run(cmd).await?;
            assert_eq!(unsupported.status.code(), Some(1));
            assert!(
                String::from_utf8_lossy(&unsupported.stderr).contains("No native Kuru release")
            );
            let name = format!("{NAME}-{id}");
            let base = launcher.parent().unwrap();
            let path = base
                .ancestors()
                .map(|path| path.join("node_modules").join(&name).join("package.json"))
                .find(|p| p.exists())
                .context("installed native package")?;
            let original = fs::read(&path)?;
            for (field, value) in [
                ("name", json!(NAME)),
                ("version", json!(format!("{VERSION}-{id}"))),
                ("kuruTarget", json!("other")),
                ("kuruBytes", json!(1)),
                ("os", json!(["other"])),
                ("cpu", json!(["other"])),
            ] {
                let mut manifest: Value = serde_json::from_slice(&original)?;
                manifest[field] = value;
                fs::write(&path, serde_json::to_vec(&manifest)?)?;
                let substituted = run(isolated(directory, &global)).await?;
                assert_eq!(substituted.status.code(), Some(1));
                assert!(
                    String::from_utf8_lossy(&substituted.stderr)
                        .contains("Inconsistent Kuru native package")
                );
            }
            fs::write(&path, original)?;
            // A package higher up in an enclosing project is not part of
            // this installation. Missing dependencies fail closed.
            let outside = directory.join("node_modules").join(&name);
            fs::create_dir_all(outside.parent().unwrap())?;
            fs::rename(path.parent().unwrap(), &outside)?;
            let absent = run(isolated(directory, &global)).await?;
            assert_eq!(absent.status.code(), Some(1));
            let error = String::from_utf8_lossy(&absent.stderr);
            assert!(error.contains(&format!("{name}@{VERSION}")));
            assert!(error.contains("--include=optional"));
        }
        Ok(())
    }

    #[tokio::test]
    #[ignore = "run through delivery's test:npm with the package-owned Node and npm tools"]
    async fn npm_installs_only_the_matching_release_and_launches_offline() -> Result<()> {
        fixture("npm").await
    }

    #[tokio::test]
    #[ignore = "optional second-client check with an explicitly selected pnpm"]
    async fn pnpm_installs_the_same_native_package() -> Result<()> {
        fixture("pnpm").await
    }
}

fn native_steps(steps: &[Value], input: &Value) -> Result<()> {
    let find = |script: &str| {
        steps
            .iter()
            .position(|step| step["run"] == script)
            .with_context(|| format!("missing {script}"))
    };
    let setup = find("mise run //packages/kuru-delivery:setup:npm")?;
    let test = find("mise run //packages/kuru-delivery:test:npm:native")?;
    ensure!(
        setup < test && steps[test]["env"] == *input,
        "wrong npm input or setup order"
    );
    for i in [setup, test] {
        ensure!(
            steps[i]["if"].is_null() && steps[i]["continue-on-error"].is_null(),
            "native npm acceptance is required"
        );
    }
    ensure!(steps[test + 1..].iter().any(|step| {
        step["run"].as_str().is_some_and(|cmd| {
            cmd.starts_with("git diff --exit-code -- ")
                && cmd.contains("packages/kuru-delivery/mise.npm.lock")
        })
    }));
    Ok(())
}

#[test]
fn native_acceptance_prepares_every_embedded_input_on_a_fresh_host() -> Result<()> {
    let config: toml::Value = toml::from_str(include_str!("../mise.toml"))?;
    let depends = config["tasks"]["test:npm:native"]["depends"]
        .as_array()
        .context("native npm test dependencies")?;
    for required in [
        "//packages/kuru-connectors:speech:prepare",
        "//packages/kuru-memory:bundle:prepare",
    ] {
        ensure!(
            depends.iter().any(|task| task.as_str() == Some(required)),
            "native npm acceptance must prepare {required} before building Kuru"
        );
    }
    Ok(())
}

#[test]
fn native_npm_and_embedded_tests_share_the_runtime_profile() -> Result<()> {
    let delivery: toml::Value = toml::from_str(include_str!("../mise.toml"))?;
    let npm = &delivery["tasks"]["test:npm:native"];
    for host in ["run", "run_windows"] {
        let script = npm[host].as_str().context("native npm test script")?;
        ensure!(script.contains("mise run //apps/kuru-tui:test:installed-npm"));
    }
    let tui: toml::Value = toml::from_str(include_str!("../../../apps/kuru-tui/mise.toml"))?;
    for name in ["test", "test:embedded-runtime", "test:installed-npm"] {
        let script = tui["tasks"][name]["run"]
            .as_str()
            .context("installed app test")?;
        ensure!(
            script.contains("--all-features")
                && !script.contains("profile.test.")
                && !script.contains("--profile")
                && !script.contains("--release"),
            "{name} must reuse the app test profile and features"
        );
    }
    Ok(())
}

#[test]
fn each_native_job_selects_the_checked_image_before_promotion() -> Result<()> {
    for (workflow, job, input) in [
        (
            include_str!("../../../.github/workflows/native-tests.yml"),
            "install",
            json!({"KURU_NPM_TEST_BINARY":"${{ runner.temp }}/kuru-bin/kuru${{ runner.os == 'Windows' && '.exe' || '' }}"}),
        ),
        (
            include_str!("../../../.github/workflows/ci.yml"),
            "native-build",
            json!({"KURU_NPM_TEST_BINARY":"${{ github.workspace }}/target/${{ matrix.target }}/release/kuru"}),
        ),
        (
            include_str!("../../../.github/workflows/release.yml"),
            "verify-staged",
            json!({
                "KURU_NPM_RELEASE_DIR":"${{ github.workspace }}/candidate/dist",
                "KURU_NPM_VERSION":"${{ needs.plan.outputs.version }}",
                "KURU_NPM_TARGET":"${{ matrix.target }}"
            }),
        ),
    ] {
        let wf: Value = serde_yaml_ng::from_str(workflow)?;
        let steps = wf["jobs"][job]["steps"]
            .as_array()
            .context("native steps")?;
        native_steps(steps, &input)?;
        let i = steps
            .iter()
            .position(|s| s["name"] == "Accept the native package through npm")
            .context("npm step")?;
        for key in input.as_object().unwrap().keys() {
            let mut changed = steps.clone();
            changed[i]["env"][key] = json!("unverified");
            ensure!(native_steps(&changed, &input).is_err());
        }
        let mut changed = steps.clone();
        changed[i]["if"] = json!("runner.os == 'Linux'");
        ensure!(native_steps(&changed, &input).is_err());
        changed.remove(i);
        ensure!(native_steps(&changed, &input).is_err());
        changed.insert(0, steps[i].clone());
        ensure!(native_steps(&changed, &input).is_err());
    }
    Ok(())
}

fn publish_contract(wf: &Value) -> Result<()> {
    let jobs = wf["jobs"].as_object().context("release jobs")?;
    let cmd = "mise run //packages/kuru-delivery:release:npm";
    let steps = |id: &str| {
        jobs.get(id)
            .and_then(|job| job["steps"].as_array())
            .context("release steps")
    };
    let required = |step: &Value| step["if"].is_null() && step["continue-on-error"].is_null();
    let plan = steps("plan")?;
    let preflight = plan.last().context("preflight")?;
    ensure!(
        required(preflight)
            && preflight["run"] == cmd
            && preflight["env"] == json!({"RELEASE_VERSION":"${{ steps.plan.outputs.version }}"})
    );
    ensure!(plan.iter().any(|s| s["id"] == "plan" && required(s)));
    ensure!(jobs["bump"]["needs"] == "plan");
    for (name, job) in jobs {
        if name == "publish-npm" {
            continue;
        }
        ensure!(job["environment"] != "npm" && job["environment"]["name"] != "npm");
        if matches!(name.as_str(), "plan" | "assemble-candidate") {
            ensure!(job["permissions"]["id-token"].is_null() && job["permissions"] != "write-all");
        }
    }

    let assembly = &jobs["assemble-candidate"];
    ensure!(
        assembly["outputs"]["npm_manifest"] == "${{ steps.npm-manifest.outputs.sha256 }}"
            && assembly["outputs"]["npm_artifact"]
                == "${{ steps.npm-packages.outputs.artifact-id }}"
    );
    let parts = steps("assemble-candidate")?;
    let at = parts
        .iter()
        .position(|s| s["id"] == "npm-manifest")
        .context("npm manifest")?;
    let package = &parts[at];
    ensure!(
        required(package)
            && parts[..at].iter().any(|s| s["run"]
                .as_str()
                .is_some_and(|run| run.contains("release:tool -- assemble")))
    );
    ensure!(package["env"]["RELEASE_VERSION"] == "${{ needs.plan.outputs.version }}");
    let script = package["run"].as_str().context("packaging script")?;
    for item in [
        "release:tool -- npm --version \"$RELEASE_VERSION\" --directory dist --output npm-packages",
        "sha512sum -- *.tgz > SHA512SUMS",
        "sha256sum SHA512SUMS",
        "\"$GITHUB_OUTPUT\"",
    ] {
        ensure!(script.contains(item));
    }
    let upload = parts.get(at + 1).context("npm upload")?;
    ensure!(
        required(upload)
            && upload["id"] == "npm-packages"
            && upload["with"]["path"] == "npm-packages/"
            && upload["with"]["if-no-files-found"] == "error"
    );

    let job = jobs.get("publish-npm").context("publisher")?;
    ensure!(
        required(job) && job["needs"] == json!(["plan", "bump", "assemble-candidate", "publish"])
    );
    ensure!(job["environment"] == "npm" && job["runs-on"] == "ubuntu-latest");
    ensure!(job["permissions"] == json!({"contents":"read","id-token":"write"}));
    let publish = steps("publish-npm")?;
    ensure!(publish.len() == 5 && publish.iter().all(required));
    for (action, step) in [
        ("actions/upload-artifact", upload),
        ("actions/checkout", &publish[0]),
        ("jdx/mise-action", &publish[1]),
        ("actions/download-artifact", &publish[3]),
    ] {
        let (name, pin) = step["uses"]
            .as_str()
            .and_then(|s| s.split_once('@'))
            .context("pinned npm delivery action")?;
        ensure!(name == action && pin.len() == 40 && pin.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    ensure!(
        publish[0]["with"]
            == json!({"ref":"${{ needs.bump.outputs.sha }}","persist-credentials":false})
    );
    ensure!(
        publish[1]["with"]["install_args"] == "-C packages/kuru-delivery -E npm --locked node npm"
    );
    let check = publish[2]["run"].as_str().context("selection guard")?;
    ensure!(
        check.contains("git rev-parse HEAD")
            && check.contains("ARTIFACT_ID")
            && check.contains("MANIFEST_SHA")
    );
    ensure!(
        publish[3]["with"]
            == json!({
                "artifact-ids":"${{ needs.assemble-candidate.outputs.npm_artifact }}",
                "merge-multiple":true, "path":"${{ runner.temp }}/npm-packages"
            })
    );
    ensure!(
        publish[4]["run"] == cmd
            && publish[4]["env"]
                == json!({
                    "KURU_NPM_PACKAGES":"${{ runner.temp }}/npm-packages",
                    "KURU_NPM_MANIFEST":"${{ needs.assemble-candidate.outputs.npm_manifest }}",
                    "RELEASE_VERSION":"${{ needs.plan.outputs.version }}"
                })
    );
    Ok(())
}

#[test]
fn only_release_can_publish_the_complete_checked_npm_artifact() -> Result<()> {
    let wf: Value =
        serde_yaml_ng::from_str(include_str!("../../../.github/workflows/release.yml"))?;
    publish_contract(&wf)?;
    for (path, bad) in [
        ("/jobs/bump/needs", json!("tests")),
        ("/jobs/assemble-candidate/outputs/npm_manifest", Value::Null),
        ("/jobs/assemble-candidate/outputs/npm_artifact", Value::Null),
        ("/jobs/publish-npm/needs", json!(["assemble-candidate"])),
        ("/jobs/publish-npm/environment", json!("development")),
        ("/jobs/publish-npm/permissions", json!("write-all")),
        ("/jobs/publish-npm/steps/0/with/ref", json!("main")),
        (
            "/jobs/publish-npm/steps/1/uses",
            json!("jdx/mise-action@main"),
        ),
        ("/jobs/publish-npm/steps/2/run", json!("true")),
        ("/jobs/publish-npm/steps/3/with/artifact-ids", json!("1")),
        (
            "/jobs/publish-npm/steps/4/env/KURU_NPM_MANIFEST",
            json!("wrong"),
        ),
        ("/jobs/publish-npm/steps/4/run", json!("npm publish")),
    ] {
        let mut edited = wf.clone();
        *edited.pointer_mut(path).context("npm policy location")? = bad;
        ensure!(publish_contract(&edited).is_err(), "unprotected {path}");
    }
    for job in ["plan", "assemble-candidate"] {
        let mut edited = wf.clone();
        edited["jobs"][job]["permissions"] = json!({"id-token":"write"});
        ensure!(publish_contract(&edited).is_err());
    }
    Ok(())
}
