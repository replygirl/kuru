//! Replay the handoff from an anonymous release download to the isolated
//! install. No native command runs and no GitHub request leaves loopback.
use super::*;
use crate::{
    published::fixture::{Catalog, TARGET, VERSION},
    shell_support,
};
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const ENGINE: &[u8] = b"fixture Dolt";
const LICENSES: &[u8] = b"fixture licenses";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fault {
    None,
    Tag,
    Installed,
    Support,
    Session,
    Revision,
    History,
    Engine,
    License,
}

pub(super) struct Commands {
    fault: Fault,
    cleanup: Arc<AtomicBool>,
}

impl Commands {
    fn install(self, root: &Path, executable: &Path) -> Result<MiseInstall> {
        let project = root.join("project");
        fs::create_dir(&project)?;
        fs::write(project.join("mise.toml"), MISE_CONFIG)?;
        let data = root.join("mise");
        let binary = data.join("installs/kuru.exe");
        fs::create_dir_all(binary.parent().unwrap())?;
        let image = if self.fault == Fault::Installed {
            0xaa64
        } else {
            0x8664
        };
        fs::write(binary, tests::pe_image(image))?;
        Ok(MiseInstall {
            root: root.into(),
            project,
            executable: executable.into(),
            environment: vec![("MISE_DATA_DIR".into(), data.into_os_string())],
            data: root.join("cold-kuru-data"),
            engine_cache: root.join("cold-engine-cache"),
            commands: Vec::new(),
            memory_attempted: false,
            replay: Some(self),
        })
    }

    pub(super) fn output(
        &self,
        install: &MiseInstall,
        phase: &str,
        args: &[OsString],
    ) -> Result<Output> {
        let text = match phase {
            "mise-version" => format!("{WORKFLOW_MISE_VERSION} windows-x64\n"),
            "mise-config-before" | "mise-config-after" => {
                json!([{"path":install.project.join("mise.toml")}]).to_string()
            }
            "mise-setting" => "false".into(),
            "mise-url-replacements" => "{}".into(),
            "mise-use" => {
                assert_eq!(args[1], format!("github:{REPOSITORY}@{VERSION}").as_str());
                String::new()
            }
            "mise-which" => install
                .root
                .join("mise/installs/kuru.exe")
                .display()
                .to_string(),
            "installed-version" => format!("kuru {VERSION}"),
            "installed-shell-support" | "installed-man" => {
                let shell = args.last().unwrap().to_str().unwrap();
                if self.fault == Fault::Support {
                    "wrong".into()
                } else {
                    shell.into()
                }
            }
            "demo-conversation" => {
                assert!(
                    args.windows(2)
                        .any(|pair| pair[0] == "--provider" && pair[1] == "demo")
                );
                let cache = install.engine_cache.join("test-engine").join(TARGET);
                fs::create_dir_all(&cache)?;
                fs::write(
                    cache.join("dolt.exe"),
                    if self.fault == Fault::Engine {
                        b"wrong"
                    } else {
                        ENGINE
                    },
                )?;
                fs::write(
                    cache.join("LICENSES"),
                    if self.fault == Fault::License {
                        b"wrong"
                    } else {
                        LICENSES
                    },
                )?;
                json!({"text":"first","session":"session-one"}).to_string()
            }
            "resumed-conversation" => {
                assert!(
                    args.windows(2)
                        .any(|pair| pair[0] == "--resume" && pair[1] == "session-one")
                );
                let id = if self.fault == Fault::Session {
                    "other"
                } else {
                    "session-one"
                };
                json!({"text":"second","session":id}).to_string()
            }
            "memory-status-before" | "memory-status-after" => {
                let second = phase == "memory-status-after" && self.fault != Fault::Revision;
                json!({"engine":"dolt","revision": if second { "two" } else { "one" }}).to_string()
            }
            "memory-history" => {
                let mut entries = vec![json!({"hash":"two"})];
                if self.fault != Fault::History {
                    entries.push(json!({"hash":"one"}));
                }
                json!(entries).to_string()
            }
            "sessions" => json!([{"id":"session-one","turns":2}]).to_string(),
            "memory-cleanup" => {
                assert_eq!(args[4], install.project.as_os_str());
                assert_eq!(args[6], install.data.as_os_str());
                assert_eq!(args[7..], ["memory", "purge", "--yes"]);
                assert!(!self.cleanup.swap(true, Ordering::SeqCst));
                String::new()
            }
            _ => anyhow::bail!("unexpected command {phase}"),
        };
        Ok(Output {
            status: Default::default(),
            stdout: text.into_bytes(),
            stderr: Vec::new(),
        })
    }
}

fn published_assets(root: &Path, target: &targets::Target) -> Result<Catalog> {
    let binary = root.join("kuru.exe");
    fs::write(&binary, tests::pe_image(0x8664))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o700))?;
    }
    let output = root.join("packages");
    fs::create_dir(&output)?;
    let archive = archive::package(&binary, TARGET, VERSION, &output)?;
    let files = shell_support::Files(
        ["bash", "zsh", "fish", "powershell", "man"].map(|text| text.as_bytes().to_vec()),
    );
    let mut assets = expected_assets(VERSION)?
        .into_iter()
        .filter(|name| name != "SHA256SUMS")
        .map(|name| (name, b"other target".to_vec()))
        .collect::<BTreeMap<_, _>>();
    assets.insert(archive::archive_name(VERSION, TARGET)?, fs::read(archive)?);
    assets.insert(
        shell_support::archive_name(VERSION, TARGET)?,
        shell_support::encode(&files, target)?,
    );
    Ok(Catalog::new(assets))
}

#[tokio::test]
async fn only_a_matching_installed_release_and_two_durable_turns_produce_a_receipt() -> Result<()> {
    let root = tempfile::tempdir()?;
    let target = targets::find(TARGET)?;
    let catalog = published_assets(root.path(), target)?;
    let manifest = root.path().join("manifest.json");
    let mise = root.path().join("mise.exe");
    fs::write(&mise, b"fixture only")?;
    fs::write(
        &manifest,
        serde_json::to_vec(&json!({
            "schema_version":2, "version":"test-engine", "assets":[{
                "target":TARGET,"provenance":"upstream","executable_name":"dolt.exe",
                "executable_bytes":ENGINE.len(),"executable_sha256":archive::digest(ENGINE),
                "license_bytes":LICENSES.len(),"license_sha256":archive::digest(LICENSES)
            }]
        }))?,
    )?;
    let mut server = catalog.serve(false).await?;
    for (fault, reason, attempted) in [
        (Fault::Tag, "different commit", false),
        (
            Fault::Installed,
            "differs from the independently verified archive",
            false,
        ),
        (Fault::Support, "shell support differs", false),
        (Fault::Session, "resume the same session", true),
        (Fault::Revision, "distinct revisions", true),
        (Fault::History, "absent from memory history", true),
        (Fault::Engine, "executable differs", true),
        (Fault::License, "licenses differ", true),
        (Fault::None, "", true),
    ] {
        let evidence = root.path().join(format!("{fault:?}.json"));
        let options = Options {
            version: VERSION.into(),
            expected_sha: if fault == Fault::Tag { "c" } else { "a" }.repeat(40),
            mise: mise.clone(),
            manifest: manifest.clone(),
            evidence: evidence.clone(),
            run_url: format!("https://github.com/{REPOSITORY}/actions/runs/123"),
            target: Some(TARGET.into()),
        };
        let cleanup = Arc::new(AtomicBool::new(false));
        let commands = Commands {
            fault,
            cleanup: cleanup.clone(),
        };
        let result = verify(
            options,
            target,
            || Ok(server.github.clone()),
            |root, exe| commands.install(root, exe),
        )
        .await;
        assert_eq!(
            cleanup.load(Ordering::SeqCst),
            attempted,
            "{fault:?}: {result:?}"
        );
        if fault != Fault::None {
            let error = result.unwrap_err();
            assert!(error.to_string().contains(reason), "{fault:?}: {error:#}");
            assert!(!evidence.exists());
            continue;
        }
        result?;
        let receipt: Value = serde_json::from_slice(&fs::read(&evidence)?)?;
        assert_eq!(receipt["target"], TARGET);
        assert_eq!(receipt["pe_machine"], "AMD64");
        assert_eq!(
            receipt["installed_sha256"],
            archive::digest(&tests::pe_image(0x8664))
        );
        assert_eq!(receipt["first_revision"], "one");
        assert_eq!(receipt["second_revision"], "two");
        assert_eq!(receipt["engine"]["version"], "test-engine");
        assert_eq!(receipt["cleanup_confirmed"], true);
    }
    server.tasks.shutdown().await;
    Ok(())
}
