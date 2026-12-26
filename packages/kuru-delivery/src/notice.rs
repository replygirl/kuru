//! Personal, bounded release availability advice; never installation authority.

use std::{
    ffi::OsStr,
    fs::File,
    io::{Read, Write},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Result, ensure};
use kuru_platform::fs::{Directory, Publication};
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;
use url::Url;

use crate::{archive, staging::Stage};

const ENDPOINT: &str = "https://github.com/replygirl/kuru/releases/latest/download/SHA256SUMS";
const CACHE_LIMIT: usize = 4096;
const MANIFEST_LIMIT: usize = 64 * 1024;
const INTERVAL: u64 = 24 * 60 * 60;
const FUTURE_SKEW: u64 = 5 * 60;
// Detect an unavailable connection or a silent read. Streaming a manifest
// inside the byte limit may take any number of successful reads.
const READ_IDLE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Newer,
    Current,
    Failed,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Failure {
    Offline,
    Http,
    Malformed,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Cache {
    schema_version: u8,
    checked_at: u64,
    checked_by: String,
    outcome: Outcome,
    latest: Option<String>,
    failure: Option<Failure>,
}

fn numbers(version: &str) -> Result<[u64; 3]> {
    ensure!(version.len() <= 64, "version exceeds limit");
    let version = archive::checked_version(version)?;
    let triple = version
        .split_once('-')
        .map_or(version, |(triple, _)| triple);
    let mut parts = triple.split('.');
    let mut values = [0; 3];
    for value in &mut values {
        let part = parts
            .next()
            .ok_or_else(|| anyhow::anyhow!("invalid version"))?;
        ensure!(part == "0" || !part.starts_with('0'), "invalid version");
        *value = part.parse()?;
    }
    Ok(values)
}

fn stable(version: &str) -> Result<[u64; 3]> {
    ensure!(
        !version.contains('-') && !version.starts_with('v'),
        "not a stable version"
    );
    numbers(version)
}

/// Select one exact host archive from the bounded public checksum manifest.
/// Neither its bytes nor archive names grant execution authority.
pub fn latest_version(manifest: &[u8], target: &str) -> Result<String> {
    ensure!(manifest.len() <= MANIFEST_LIMIT, "manifest exceeds limit");
    let target = crate::targets::find(target)?;
    let suffix = format!("-{}.{}", target.triple, target.format.extension());
    let text = std::str::from_utf8(manifest)?;
    let mut found = None;
    for line in text.lines() {
        let Some((hash, rest)) = line.split_once(' ') else {
            continue;
        };
        let Some(name) = rest.strip_prefix(' ').or_else(|| rest.strip_prefix('*')) else {
            continue;
        };
        let Some(version) = name
            .strip_prefix("kuru-")
            .and_then(|name| name.strip_suffix(&suffix))
        else {
            continue;
        };
        ensure!(found.is_none(), "ambiguous host manifest");
        ensure!(
            hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "invalid host checksum"
        );
        stable(version)?;
        found = Some(version.to_owned());
    }
    found.ok_or_else(|| anyhow::anyhow!("host archive missing"))
}

impl Cache {
    fn validate(&self) -> Result<()> {
        ensure!(self.schema_version == 1, "unknown notice cache");
        numbers(&self.checked_by)?;
        match self.outcome {
            Outcome::Failed => ensure!(
                self.latest.is_none() && self.failure.is_some(),
                "invalid failure cache"
            ),
            Outcome::Newer | Outcome::Current => {
                ensure!(self.failure.is_none(), "invalid success cache");
                let latest = stable(
                    self.latest
                        .as_deref()
                        .ok_or_else(|| anyhow::anyhow!("latest missing"))?,
                )?;
                ensure!(
                    (latest > numbers(&self.checked_by)?) == (self.outcome == Outcome::Newer),
                    "invalid version outcome"
                );
            }
        }
        Ok(())
    }

    fn due(&self, running: &str, now: u64) -> bool {
        self.checked_by != running
            || self.checked_at > now.saturating_add(FUTURE_SKEW)
            || now.saturating_sub(self.checked_at) >= INTERVAL
    }

    fn advice(&self, running: &str, hint: Option<&str>) -> Option<String> {
        let latest = self.latest.as_deref()?;
        if stable(latest).ok()? <= numbers(running).ok()? {
            return None;
        }
        let command = hint.map(str::to_owned).unwrap_or_else(|| format!(
            "kuru update --version {latest} --release-base https://github.com/replygirl/kuru/releases/download/v{latest}"
        ));
        Some(format!(
            "Kuru {latest} is available (installed {running}). Update: {command}"
        ))
    }
}

struct Stored {
    directory: Directory,
    previous: Option<File>,
    cache: Option<Cache>,
}

impl Stored {
    fn open(data: PathBuf) -> Result<Self> {
        let directory = Directory::ensure_private(&data.join("update"))?;
        let previous = match directory.read(OsStr::new("notice.json")) {
            Ok(file) => Some(file),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        let cache = if let Some(file) = &previous {
            let mut bytes = Vec::new();
            file.take(CACHE_LIMIT as u64 + 1).read_to_end(&mut bytes)?;
            directory.verify(OsStr::new("notice.json"), file)?;
            if bytes.len() <= CACHE_LIMIT {
                serde_json::from_slice::<Cache>(&bytes)
                    .ok()
                    .filter(|cache| cache.validate().is_ok())
            } else {
                None
            }
        } else {
            None
        };
        Ok(Self {
            directory,
            previous,
            cache,
        })
    }

    fn save(&self, cache: &Cache) -> Result<()> {
        cache.validate()?;
        let bytes = serde_json::to_vec(cache)?;
        ensure!(bytes.len() <= CACHE_LIMIT, "cache exceeds limit");
        let stage = Stage::create(&self.directory, ".notice-")?;
        let mut payload = stage.directory().create_new(OsStr::new("notice.json"))?;
        payload.write_all(&bytes)?;
        payload.sync_all()?;
        let mode = match &self.previous {
            Some(file) => {
                self.directory.verify(OsStr::new("notice.json"), file)?;
                Publication::ReplaceRegular
            }
            None => Publication::New,
        };
        self.directory.publish_file(
            stage.directory(),
            OsStr::new("notice.json"),
            &payload,
            OsStr::new("notice.json"),
            mode,
        )?;
        drop(payload);
        stage.finish()?;
        Ok(())
    }
}

fn clock() -> Option<u64> {
    Some(SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs())
}

fn endpoint() -> Result<Url> {
    #[cfg(feature = "test-support")]
    if let Ok(endpoint) = std::env::var("KURU_TEST_UPDATE_NOTICE_ENDPOINT") {
        let url = Url::parse(&endpoint)?;
        validate_url(&url)?;
        return Ok(url);
    }
    Ok(Url::parse(ENDPOINT)?)
}

#[cfg(feature = "test-support")]
fn validate_url(url: &Url) -> Result<()> {
    ensure!(
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "invalid notice destination"
    );
    Ok(())
}

fn transport() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .read_timeout(READ_IDLE)
        .retry(reqwest::retry::never())
        .user_agent("kuru-update-notice")
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5
                || attempt.url().scheme() != "https"
                || attempt.url().host_str().is_none()
                || !attempt.url().username().is_empty()
                || attempt.url().password().is_some()
                || attempt.url().fragment().is_some()
            {
                attempt.error("invalid notice redirect")
            } else {
                attempt.follow()
            }
        }))
}

fn client() -> Result<reqwest::Client> {
    let builder = transport().https_only(true);
    #[cfg(feature = "test-support")]
    let builder = if let Some(path) = std::env::var_os("KURU_TEST_UPDATE_NOTICE_CA_PEM") {
        let mut pem = Vec::new();
        File::open(path)?
            .take(16 * 1024 + 1)
            .read_to_end(&mut pem)?;
        ensure!(
            !pem.is_empty() && pem.len() <= 16 * 1024,
            "invalid fixture CA"
        );
        builder.tls_certs_merge([reqwest::Certificate::from_pem(&pem)?])
    } else {
        builder
    };
    Ok(builder.build()?)
}

async fn fetch(target: &str) -> std::result::Result<String, Failure> {
    let client = client().map_err(|_| Failure::Offline)?;
    let url = endpoint().map_err(|_| Failure::Malformed)?;
    let response = client.get(url).send().await.map_err(|_| Failure::Offline)?;
    read_notice(response, target).await
}

async fn read_notice(
    mut response: reqwest::Response,
    target: &str,
) -> std::result::Result<String, Failure> {
    if !response.status().is_success() {
        return Err(Failure::Http);
    }
    if response
        .content_length()
        .is_some_and(|length| length > MANIFEST_LIMIT as u64)
    {
        return Err(Failure::Malformed);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Failure::Offline)? {
        if bytes.len().saturating_add(chunk.len()) > MANIFEST_LIMIT {
            return Err(Failure::Malformed);
        }
        bytes.extend_from_slice(&chunk);
    }
    latest_version(&bytes, target).map_err(|_| Failure::Malformed)
}

/// Explicit diagnostics share the host manifest and ownership hint, never
/// the interactive preference, cache or installation path.
#[derive(Debug, Eq, PartialEq)]
pub enum ReleaseCheck {
    Current { latest: String },
    Available { latest: String, command: String },
    Unreachable,
    Malformed,
}

fn manager_hint() -> Result<Option<&'static str>> {
    #[cfg(unix)]
    return Ok(crate::ownership::resolved_manager(
        &std::env::current_exe()?,
        &crate::ownership::OwnershipEnv::capture(),
    )?
    .map(crate::ownership::Manager::update_hint));
    #[cfg(windows)]
    return Ok(
        crate::npm::owns(&std::env::current_exe()?.canonicalize()?)?.then_some(crate::npm::UPDATE)
    );
    #[cfg(not(any(unix, windows)))]
    Ok(None)
}

fn compare(running: &str, latest: String, manager: Option<&str>) -> ReleaseCheck {
    match (numbers(running), stable(&latest)) {
        (Ok(installed), Ok(available)) if available > installed => {
            // Show no network address in diagnostics. The ordinary updater
            // accepts KURU_RELEASE_BASE or an explicit release directory.
            let command = manager.map(str::to_owned).unwrap_or_else(|| {
                format!("kuru update --version {latest} --release-base RELEASE_BASE")
            });
            ReleaseCheck::Available { latest, command }
        }
        (Ok(_), Ok(_)) => ReleaseCheck::Current { latest },
        _ => ReleaseCheck::Malformed,
    }
}

pub async fn check_release(running: &str) -> ReleaseCheck {
    let Ok(target) = archive::host_target() else {
        return ReleaseCheck::Malformed;
    };
    match fetch(target).await {
        Ok(latest) => match tokio::task::spawn_blocking(manager_hint).await {
            Ok(Ok(manager)) => compare(running, latest, manager),
            _ => ReleaseCheck::Unreachable,
        },
        Err(Failure::Malformed) => ReleaseCheck::Malformed,
        Err(Failure::Http | Failure::Offline) => ReleaseCheck::Unreachable,
    }
}

fn publish(result: &Mutex<Option<String>>, advice: Option<String>) {
    if let Ok(mut slot) = result.try_lock() {
        *slot = advice;
    }
}

/// One advisory task; no provider, installation, session or memory authority.
/// Taking the result aborts without waiting on network or a task join.
pub struct Session {
    result: Arc<Mutex<Option<String>>>,
    task: JoinHandle<()>,
}

impl Session {
    pub fn start(data: PathBuf, running: String, target: String) -> Self {
        let result = Arc::new(Mutex::new(None));
        let output = result.clone();
        let task = tokio::spawn(async move {
            let manager_hint = tokio::task::spawn_blocking(manager_hint)
                .await
                .ok()
                .and_then(Result::ok)
                .flatten();
            let Some(now) = clock() else {
                return;
            };
            if numbers(&running).is_err() {
                return;
            }
            let Ok(stored) = Stored::open(data) else {
                return;
            };
            if let Some(cache) = &stored.cache {
                publish(&output, cache.advice(&running, manager_hint));
                if !cache.due(&running, now) {
                    return;
                }
            }
            let (outcome, latest, failure) = match fetch(&target).await {
                Ok(latest) => {
                    let Ok(current) = numbers(&running) else {
                        return;
                    };
                    let Ok(available) = stable(&latest) else {
                        return;
                    };
                    (
                        if available > current {
                            Outcome::Newer
                        } else {
                            Outcome::Current
                        },
                        Some(latest),
                        None,
                    )
                }
                Err(failure) => (Outcome::Failed, None, Some(failure)),
            };
            let cache = Cache {
                schema_version: 1,
                checked_at: now,
                checked_by: running.clone(),
                outcome,
                latest,
                failure,
            };
            let _ = stored.save(&cache);
            if outcome != Outcome::Failed {
                publish(&output, cache.advice(&running, manager_hint));
            }
        });
        Self { result, task }
    }

    pub fn finish(self) -> Option<String> {
        self.task.abort();
        self.result.try_lock().ok()?.take()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGET: &str = "aarch64-apple-darwin";

    #[test]
    fn explicit_advice_uses_only_versions_and_the_owning_command() {
        for hint in [
            None,
            Some("brew upgrade kuru"),
            Some("mise upgrade github:replygirl/kuru"),
            Some(crate::npm::UPDATE),
        ] {
            assert_eq!(
                compare("0.9.0", "0.10.0".into(), hint),
                ReleaseCheck::Available {
                    latest: "0.10.0".into(),
                    command: hint
                        .unwrap_or("kuru update --version 0.10.0 --release-base RELEASE_BASE")
                        .into(),
                }
            );
        }
        assert_eq!(
            compare("0.10.0", "0.9.0".into(), None),
            ReleaseCheck::Current {
                latest: "0.9.0".into()
            }
        );
        assert_eq!(
            compare("0.9.0", "0.10.0-invalid".into(), None),
            ReleaseCheck::Malformed
        );
    }

    #[tokio::test]
    async fn manifest_transport_allows_progress_beyond_one_silence_interval() -> Result<()> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}/", listener.local_addr()?);
        let client = transport().no_proxy().build()?;
        let serve = async {
            let (mut stream, _) = listener.accept().await?;
            let mut request = [0; 2048];
            ensure!(stream.read(&mut request).await? > 0);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\n")
                .await?;
            Ok::<_, anyhow::Error>(stream)
        };
        let (response, stream) = tokio::time::timeout(Duration::from_secs(15), async {
            tokio::join!(client.get(url).send(), serve)
        })
        .await?;
        let (mut response, mut stream) = (response?, stream?);
        tokio::time::pause();
        for byte in b"abc" {
            tokio::time::advance(READ_IDLE / 2).await;
            // Real socket delivery must run before the clock jumps again.
            tokio::time::resume();
            stream.write_all(&[*byte]).await?;
            let received = tokio::time::timeout(READ_IDLE, response.chunk()).await??;
            assert_eq!(received.unwrap().as_ref(), &[*byte]);
            tokio::time::pause();
        }
        assert!(
            tokio::time::timeout(READ_IDLE * 2, response.chunk())
                .await?
                .unwrap_err()
                .is_timeout()
        );
        Ok(())
    }

    fn manifest(version: &str) -> Vec<u8> {
        format!("{}  kuru-{version}-{TARGET}.tar.gz\n", "a".repeat(64)).into_bytes()
    }
    fn cache(now: u64) -> Cache {
        Cache {
            schema_version: 1,
            checked_at: now,
            checked_by: "0.9.0".into(),
            outcome: Outcome::Newer,
            latest: Some("0.10.0".into()),
            failure: None,
        }
    }

    async fn notice_response() -> (reqwest::Response, tokio::net::TcpStream) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/SHA256SUMS", listener.local_addr().unwrap());
        let client = transport().no_proxy().build().unwrap();
        let (response, socket) = tokio::time::timeout(Duration::from_secs(5), async {
            tokio::join!(client.get(url).send(), async {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    assert!(request.len() < 4096);
                    request.push(socket.read_u8().await.unwrap());
                }
                let size = 1 + manifest("0.10.0").len();
                socket
                    .write_all(
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {size}\r\n\r\n").as_bytes(),
                    )
                    .await
                    .unwrap();
                socket
            })
        })
        .await
        .unwrap();
        (response.unwrap(), socket)
    }

    #[tokio::test]
    async fn notice_reads_renew_on_progress_and_stop_on_silence() {
        use tokio::io::AsyncWriteExt;
        let (mut response, mut socket) = notice_response().await;
        // Advance only between actual network observations. The loopback
        // reads use the real clock so runtime auto-advance cannot race I/O.
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(3)).await;
        tokio::time::resume();
        socket.write_all(b"\n").await.unwrap();
        assert_eq!(response.chunk().await.unwrap().unwrap().as_ref(), b"\n");
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(3)).await;
        tokio::time::resume();
        socket.write_all(&manifest("0.10.0")).await.unwrap();
        assert_eq!(read_notice(response, TARGET).await, Ok("0.10.0".into()));

        let (stalled, _held) = notice_response().await;
        tokio::time::pause();
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(7), read_notice(stalled, TARGET))
                .await
                .unwrap(),
            Err(Failure::Offline)
        );
    }

    #[test]
    fn notice_manifest_selects_exact_stable_host_and_rejects_ambiguous_bytes() {
        assert_eq!(
            latest_version(&manifest("0.10.0"), TARGET).unwrap(),
            "0.10.0"
        );
        let mut multiple = manifest("0.10.0");
        multiple.extend_from_slice(&manifest("0.11.0"));
        for bytes in [
            multiple,
            manifest("0.10.0-rc.1"),
            manifest("0.01.0"),
            manifest("18446744073709551616.0.0"),
            vec![b'x'; MANIFEST_LIMIT + 1],
        ] {
            assert!(latest_version(&bytes, TARGET).is_err());
        }
        assert!(latest_version(&manifest("0.10.0"), "x86_64-pc-windows-msvc").is_err());
        let mut bad = manifest("0.10.0");
        bad[0] = b'Z';
        assert!(latest_version(&bad, TARGET).is_err());
    }

    #[test]
    fn notice_cache_due_and_advice_do_not_promote_invalid_or_failed_records() {
        let now = 200000;
        let mut record = cache(now);
        record.validate().unwrap();
        assert!(!record.due("0.9.0", now + INTERVAL - 1));
        assert!(record.due("0.9.0", now + INTERVAL));
        assert!(record.due("0.9.1", now));
        record.checked_at = now + FUTURE_SKEW + 1;
        assert!(record.due("0.9.0", now));
        assert!(
            record
                .advice("0.9.0", Some("brew upgrade kuru"))
                .unwrap()
                .ends_with("Update: brew upgrade kuru")
        );
        assert!(record.advice("0.11.0", None).is_none());
        record.latest = Some("0.10.0\u{1b}[2J".into());
        assert!(record.validate().is_err());
        record.latest = None;
        record.outcome = Outcome::Failed;
        record.failure = Some(Failure::Offline);
        record.checked_at = now;
        record.validate().unwrap();
        assert!(!record.due("0.9.0", now + 1));
        assert!(record.advice("0.9.0", None).is_none());
        record.failure = None;
        assert!(record.validate().is_err());
    }

    #[test]
    fn notice_cache_checked_publication_retains_changed_target() {
        let root = tempfile::tempdir().unwrap();
        let record = cache(200000);
        let stored = Stored::open(root.path().to_owned()).unwrap();
        stored.save(&record).unwrap();
        let observed = Stored::open(root.path().to_owned()).unwrap();
        assert_eq!(
            observed.cache.as_ref().unwrap().latest.as_deref(),
            Some("0.10.0")
        );
        let stage = Stage::create(&observed.directory, ".replacement-").unwrap();
        let mut different = stage
            .directory()
            .create_new(OsStr::new("notice.json"))
            .unwrap();
        different.write_all(b"foreign-cache-bytes").unwrap();
        different.sync_all().unwrap();
        observed
            .directory
            .publish_file(
                stage.directory(),
                OsStr::new("notice.json"),
                &different,
                OsStr::new("notice.json"),
                Publication::ReplaceRegular,
            )
            .unwrap();
        drop(different);
        stage.finish().unwrap();
        assert!(observed.save(&record).is_err());
        assert_eq!(
            std::fs::read(root.path().join("update/notice.json")).unwrap(),
            b"foreign-cache-bytes"
        );
        assert!(
            std::fs::read_dir(root.path().join("update"))
                .unwrap()
                .all(|entry| entry.unwrap().file_name() == "notice.json")
        );
    }

    #[cfg(unix)]
    #[test]
    fn notice_cache_refuses_linked_public_or_symlinked_inputs() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let root = tempfile::tempdir().unwrap();
        let stored = Stored::open(root.path().to_owned()).unwrap();
        stored.save(&cache(200000)).unwrap();
        let path = root.path().join("update/notice.json");
        std::fs::hard_link(&path, root.path().join("other-link")).unwrap();
        assert!(Stored::open(root.path().to_owned()).is_err());
        std::fs::remove_file(root.path().join("other-link")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(Stored::open(root.path().to_owned()).is_err());
        std::fs::remove_file(&path).unwrap();
        symlink(root.path().join("outside"), &path).unwrap();
        assert!(Stored::open(root.path().to_owned()).is_err());
    }

    #[tokio::test]
    async fn notice_cached_newer_finishes_without_network_or_raw_cache_output() {
        let root = tempfile::tempdir().unwrap();
        Stored::open(root.path().to_owned())
            .unwrap()
            .save(&cache(clock().unwrap()))
            .unwrap();
        let mut session = Session::start(root.path().to_owned(), "0.9.0".into(), TARGET.into());
        tokio::time::timeout(Duration::from_secs(5), &mut session.task)
            .await
            .unwrap()
            .unwrap();
        let text = session.finish().unwrap();
        assert!(text.starts_with("Kuru 0.10.0 is available (installed 0.9.0)."));
        assert!(!text.contains("checked_at"));
        assert!(
            std::fs::read_dir(root.path().join("update"))
                .unwrap()
                .all(|entry| entry.unwrap().file_name() == "notice.json")
        );
    }
}
