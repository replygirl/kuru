//! Subscription storage acceptance uses a loopback issuer, a unique
//! private directory, and the platform's separate test-only service.
use std::{ffi::OsStr, fs, path::Path, time::Duration};

use kuru_delivery::command::{self, Command};

use super::*;

#[derive(Default)]
pub(super) struct Activity {
    pub(super) contacts: AtomicUsize,
    challenges: AtomicUsize,
    both_requests: Notify,
    rotations: AtomicUsize,
    hold: AtomicBool,
    refreshing: Notify,
    release: Notify,
}

impl Activity {
    pub(super) async fn challenge(&self) -> bool {
        let Ok(waiting) = self
            .challenges
            .try_update(SeqCst, SeqCst, |n| n.checked_sub(1))
        else {
            return false;
        };
        if waiting == 2 {
            // Both processes must present the old grant before either can
            // start a refresh. A sequential run would not test the lease.
            tokio::time::timeout(READY, self.both_requests.notified())
                .await
                .expect("second authenticated process never reached the issuer");
        } else {
            self.both_requests.notify_one();
        }
        true
    }

    pub(super) async fn issue(&self, body: &[u8]) -> usize {
        let Ok(refresh) = serde_json::from_slice::<Value>(body) else {
            return 0;
        };
        assert!(refresh["grant_type"] == "refresh_token");
        let number = self.rotations.fetch_add(1, SeqCst);
        assert!(refresh["refresh_token"] == format!("fixture-refresh-private-{number}"));
        if self.hold.swap(false, SeqCst) {
            self.refreshing.notify_one();
            tokio::time::timeout(READY, self.release.notified())
                .await
                .expect("test did not release the refresh");
        }
        number + 1
    }
}

fn native_required() -> bool {
    std::env::var_os("GITHUB_ACTIONS").as_deref() == Some(OsStr::new("true"))
        || std::env::var_os("KURU_TEST_NATIVE_SUBSCRIPTION").as_deref() == Some(OsStr::new("1"))
}

fn no_tokens(bytes: &[u8]) -> Result<()> {
    for token in [
        b"fixture-refresh-private".as_slice(),
        b"e30.",
        b"verifier-private",
    ] {
        ensure!(
            !bytes.windows(token.len()).any(|part| part == token),
            "a credential reached an unchecked destination"
        );
    }
    Ok(())
}

// This CLI-only fixture runs before any project database is created.
fn no_copies(root: &Path) -> Result<()> {
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            no_copies(&entry.path())?;
        } else {
            ensure!(
                kind.is_file() && entry.metadata()?.len() <= 1_048_576,
                "unexpected sign-in file"
            );
            no_tokens(&fs::read(entry.path())?)?;
        }
    }
    Ok(())
}

impl Issuer {
    fn isolated(&self, sandbox: &Sandbox) -> Command {
        let mut child = Command::new(env!("CARGO_BIN_EXE_kuru"));
        child.kill_on_drop(true).env_clear();
        #[cfg(windows)]
        child.envs(&sandbox.environment);
        #[cfg(unix)]
        {
            child.env("XDG_CONFIG_HOME", sandbox.root.path().join("config"));
            for name in [
                "PATH",
                "LLVM_PROFILE_FILE",
                "DBUS_SESSION_BUS_ADDRESS",
                "XDG_RUNTIME_DIR",
            ] {
                if let Some(value) = std::env::var_os(name) {
                    child.env(name, value);
                }
            }
        }
        child.envs(self.env());
        child
    }

    async fn invoke(&self, sandbox: &Sandbox, storage: &str, args: &[&str]) -> Result<Output> {
        let mut child = self.isolated(sandbox);
        child
            .arg("-C")
            .arg(&sandbox.project)
            .arg("--data-dir")
            .arg(&sandbox.data)
            .args(["--provider", "codex", "--no-dream"])
            .args(args)
            .env("KURU_TEST_CHATGPT_STORAGE", storage);
        let output = command::output(&mut child, Duration::from_secs(90)).await?;
        no_tokens(&output.stdout)?;
        no_tokens(&output.stderr)?;
        Ok(output)
    }

    async fn success(&self, sandbox: &Sandbox, args: &[&str]) -> Result<String> {
        let output = self.invoke(sandbox, self.storage, args).await?;
        ensure!(
            output.status.success(),
            "account command failed ({}) with {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(String::from_utf8(output.stdout)?)
    }

    async fn inspect_storage(
        &self,
        sandbox: &Sandbox,
        location: &str,
        description: &str,
    ) -> Result<()> {
        let status: Value = serde_json::from_str(&self.success(sandbox, &["auth"]).await?)?;
        ensure!(status["authenticated"] == true && status["account_id"] == FIRST);
        ensure!(status["credential_location"] == location);
        let output = self
            .invoke(sandbox, self.storage, &["doctor", "--json"])
            .await?;
        let report: Value = serde_json::from_slice(&output.stdout)?;
        let check = report["checks"]
            .as_array()
            .context("missing checks")?
            .iter()
            .find(|item| item["id"] == "chatgpt_subscription")
            .context("missing subscription check")?;
        ensure!(
            check["credential_location"] == location && check["condition"] == "credentials_present"
        );
        let text = self.invoke(sandbox, self.storage, &["doctor"]).await?;
        ensure!(String::from_utf8(text.stdout)?.contains(description));
        Ok(())
    }

    async fn retire(&self, sandbox: &Sandbox) -> Result<()> {
        let mut child = self.isolated(sandbox);
        child
            .arg("--internal-subscription-cleanup-fixture")
            .arg(&sandbox.data)
            .arg(&sandbox.project);
        let output = command::output(&mut child, Duration::from_secs(60)).await?;
        ensure!(
            output.status.success(),
            "could not retire the test credential"
        );
        Ok(())
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn absence_and_refusal_have_distinct_effects_before_any_login_traffic() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let issuer = Issuer::start().await?;
        let result = async {
            for failure in ["denied", "locked", "unavailable"] {
                let output = issuer
                    .invoke(&sandbox, failure, &["login", "--device"])
                    .await?;
                ensure!(
                    !output.status.success() && String::from_utf8(output.stderr)?.contains(failure)
                );
                ensure!(!sandbox.data.join("auth").exists());
            }
            ensure!(issuer.provider.storage.contacts.load(SeqCst) == 0);
            let text = issuer.success(&sandbox, &["login", "--device"]).await?;
            ensure!(text.contains("private credential file"));
            issuer
                .inspect_storage(&sandbox, "private_file", "private credential file")
                .await?;
            issuer.success(&sandbox, &["logout"]).await?;
            Ok(())
        }
        .await;
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

/// A locked desktop store is ordinary over SSH. History, `/auth` and sign-out
/// need no native access while the sign-in is still in its private file.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_locked_store_still_opens_the_terminal_and_allows_a_file_sign_out() -> Result<()> {
    kuru_memory::test_support::closing(async {
        #[cfg(windows)]
        let _serial = super::super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let mut issuer = Issuer::start().await?;
        let result = async {
            issuer.success(&sandbox, &["login", "--device"]).await?;
            issuer.storage = "locked";
            let refused = issuer.invoke(&sandbox, "locked", &["models"]).await?;
            ensure!(
                !refused.status.success() && String::from_utf8(refused.stderr)?.contains("locked")
            );
            let mut terminal = issuer.terminal(
                &sandbox,
                "test-locked-storage",
                "codex",
                &[],
                &["ChatGPT credential store is locked", "↵ send"],
            )?;
            terminal.send(b"/auth\r")?;
            let shown = ["authenticated: true", "private credential file", "↵ send"];
            frame(&mut terminal, &shown, "")?;
            terminal.send(b"/logout\r")?;
            let shown = ["Signed out of ChatGPT", "acknowledged", "↵ send"];
            frame(&mut terminal, &shown, "")?;
            close(terminal)?;
            no_copies(&sandbox.data.join("auth"))
        }
        .await;
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

async fn rotate(issuer: &Issuer, sandbox: &Sandbox) -> Result<()> {
    let activity = &issuer.provider.storage;
    activity.challenges.store(2, SeqCst);
    let both = tokio::join!(
        issuer.success(sandbox, &["models"]),
        issuer.success(sandbox, &["models"])
    );
    ensure!(both.0?.contains("future-model") && both.1?.contains("future-model"));
    ensure!(
        activity.rotations.load(SeqCst) == 1,
        "concurrent clients must share a rotation"
    );
    no_copies(&sandbox.data)?;
    activity.challenges.store(1, SeqCst);
    activity.hold.store(true, SeqCst);
    let refresh = issuer.success(sandbox, &["models"]);
    tokio::pin!(refresh);
    tokio::select! {
        ()=activity.refreshing.notified()=>{},
        result=&mut refresh=>anyhow::bail!("refresh did not reach the test issuer ({})",result.is_ok()),
    }
    // Poll logout first to start a second process while refresh has the lease.
    let (logout, outcome) = tokio::join!(biased;issuer.success(sandbox,&["logout"]), async {
        activity.release.notify_one();
        refresh.await
    });
    ensure!(logout?.contains("acknowledged"));
    outcome?;
    ensure!(activity.rotations.load(SeqCst) == 2);
    let after: Value = serde_json::from_str(&issuer.success(sandbox, &["auth"]).await?)?;
    ensure!(after["authenticated"] == false && after["account_id"].is_null());
    no_copies(&sandbox.data)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_subscription_survives_restart_and_serializes_independent_clients() -> Result<()> {
    kuru_memory::test_support::closing(async {
        if !native_required() {
            return Ok(());
        }
        #[cfg(windows)]
        let _serial = super::super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let mut issuer = Issuer::start().await?;
        issuer.storage = "native";
        let result = async {
            let text = issuer.success(&sandbox, &["login", "--device"]).await?;
            ensure!(text.contains("operating system credential store"));
            issuer
                .inspect_storage(&sandbox, "native", "operating system credential store")
                .await?;
            no_copies(&sandbox.data)?;
            rotate(&issuer, &sandbox).await?;
            // Delete the native item but keep its marker, as a keychain reset
            // does. Only an explicit login may bind a new item.
            issuer.retire(&sandbox).await?;
            for args in [&["models"][..], &["logout"]] {
                let refused = issuer.invoke(&sandbox, "native", args).await?;
                ensure!(
                    !refused.status.success()
                        && String::from_utf8(refused.stderr)?.contains("run kuru login")
                );
            }
            issuer.success(&sandbox, &["login", "--device"]).await?;
            issuer
                .inspect_storage(&sandbox, "native", "operating system credential store")
                .await?;
            issuer.success(&sandbox, &["logout"]).await?;
            no_copies(&sandbox.data)
        }
        .await;
        let result = cleanup(&issuer, &sandbox, result).await;
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

async fn cleanup(issuer: &Issuer, sandbox: &Sandbox, result: Result<()>) -> Result<()> {
    if result.is_err() {
        issuer.provider.storage.release.notify_one();
        let _ = issuer.invoke(sandbox, "native", &["logout"]).await;
    }
    let retired = issuer.retire(sandbox).await;
    result.and(retired)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_storage_reopens_the_authoritative_side_of_each_interruption() -> Result<()> {
    kuru_memory::test_support::closing(async {
        if !native_required() {
            return Ok(());
        }
        #[cfg(windows)]
        let _serial = super::super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let mut issuer = Issuer::start().await?;
        let result = async {
            use std::io::Write;

            issuer.success(&sandbox, &["login", "--device"]).await?;
            let path = sandbox.data.join("auth/openai");
            let record = path.join("credentials.json");
            let old = fs::read(&record)?;
            ensure!(no_tokens(&old).is_err(), "missing private file control");
            let directory = kuru_platform::fs::Directory::ensure_private(&path)?;
            let name = "credentials-abcdefghijklmnop0123456789abcdef.tmp";
            directory.create_new(OsStr::new(name))?.write_all(&old)?;
            directory
                .create_new(OsStr::new("unrelated.tmp"))?
                .write_all(b"retain")?;
            let contacts = issuer.provider.storage.contacts.load(SeqCst);
            issuer.storage = "native";
            issuer
                .inspect_storage(&sandbox, "private_file", "private credential file")
                .await?;
            ensure!(
                old == fs::read(&record)?,
                "inspection changed the private record"
            );
            for phase in [
                "stop-before-write",
                "stop-before-marker",
                "stop-during-marker",
                "stop-after-marker",
            ] {
                let output = issuer.invoke(&sandbox, phase, &["models"]).await?;
                ensure!(
                    output.status.code() == Some(91),
                    "migration did not reach {phase}"
                );
                if phase == "stop-during-marker" {
                    let partial = fs::read_dir(&path)?
                        .find_map(|item| {
                            let entry = item.ok()?;
                            entry
                                .file_name()
                                .to_str()?
                                .starts_with("binding-")
                                .then_some(entry.path())
                        })
                        .context("the interrupted marker was not staged separately")?;
                    let fragment = fs::read(partial)?;
                    ensure!(
                        !fragment.is_empty() && serde_json::from_slice::<Value>(&fragment).is_err()
                    );
                    no_tokens(&fragment)?;
                }
                if phase != "stop-after-marker" {
                    ensure!(
                        old == fs::read(&record)?,
                        "unverified native record became authoritative"
                    );
                    issuer
                        .inspect_storage(&sandbox, "private_file", "private credential file")
                        .await?;
                }
            }
            let marker = fs::read(&record)?;
            ensure!(
                !path.join(name).try_exists()?
                    && fs::read(path.join("unrelated.tmp"))? == b"retain"
            );
            no_copies(&sandbox.data)?;
            issuer
                .inspect_storage(&sandbox, "native", "operating system credential store")
                .await?;
            for failure in ["locked", "denied", "unavailable", "file"] {
                let reason = if failure == "file" {
                    "unavailable"
                } else {
                    failure
                };
                for args in [
                    &["models"][..],
                    &["auth"],
                    &["login", "--device"],
                    &["logout"],
                ] {
                    let refused = issuer.invoke(&sandbox, failure, args).await?;
                    ensure!(
                        !refused.status.success()
                            && String::from_utf8(refused.stderr)?.contains(reason),
                        "missing {reason} refusal"
                    );
                }
                let report: Value = serde_json::from_slice(
                    &issuer
                        .invoke(&sandbox, failure, &["doctor", "--json"])
                        .await?
                        .stdout,
                )?;
                ensure!(
                    report["checks"]
                        .as_array()
                        .context("missing report")?
                        .iter()
                        .any(|row| row["id"] == "chatgpt_subscription"
                            && row["credential_issue"] == reason)
                );
                ensure!(fs::read(&record)? == marker);
            }
            ensure!(
                issuer.provider.storage.contacts.load(SeqCst) == contacts,
                "migration or refused access contacted the issuer"
            );
            ensure!(
                issuer
                    .success(&sandbox, &["models"])
                    .await?
                    .contains("future-model")
            );
            ensure!(issuer.provider.storage.rotations.load(SeqCst) == 0);
            issuer.success(&sandbox, &["logout"]).await?;
            no_copies(&sandbox.data)
        }
        .await;
        let result = cleanup(&issuer, &sandbox, result).await;
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn terminal_shows_the_native_location_on_success_and_status() -> Result<()> {
    kuru_memory::test_support::closing(async {
        if !native_required() {
            return Ok(());
        }
        #[cfg(windows)]
        let _serial = super::super::SERIAL.lock().await;
        let sandbox = Sandbox::warmed().await?;
        let mut issuer = Issuer::start().await?;
        issuer.storage = "native";
        let result = (|| {
            let mut terminal = issuer.terminal(
                &sandbox,
                "test-native-storage",
                "codex",
                &[],
                &["Signed out of ChatGPT", "↵ send"],
            )?;
            terminal.send(b"/login --device\r")?;
            frame(&mut terminal, &[CODE], "")?;
            frame(
                &mut terminal,
                &[
                    "Signed in to ChatGPT",
                    "operating system credential store",
                    "↵ send",
                ],
                "",
            )?;
            terminal.send(b"/auth\r")?;
            frame(
                &mut terminal,
                &[
                    "authenticated: true",
                    FIRST,
                    "Sign-in storage · operating system credential store",
                    "↵ send",
                ],
                "",
            )?;
            terminal.send(b"/logout\r")?;
            frame(
                &mut terminal,
                &["Signed out of ChatGPT", "acknowledged", "↵ send"],
                "",
            )?;
            close(terminal)?;
            no_copies(&sandbox.data.join("auth"))
        })();
        let result = cleanup(&issuer, &sandbox, result).await;
        #[cfg(windows)]
        let result = sandbox.release(result);
        result
    })
    .await
}
