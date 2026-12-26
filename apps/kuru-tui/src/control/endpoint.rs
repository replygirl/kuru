//! Local discovery belongs to the session driver, never to a memory client.
//! Both sides require the private record for this particular generation.
use super::io::{self, Input, Output, TIMEOUT};
use anyhow::{Context, Result, ensure};
use kuru_platform::fs::{Directory, NameRetention, Privacy, Publication};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
use uuid::Uuid;

#[cfg(unix)]
use kuru_platform::local_ipc as ipc;
#[cfg(windows)]
use kuru_platform::windows::pipe as ipc;
#[cfg(unix)]
pub(super) type Stream = tokio::net::UnixStream;
#[cfg(windows)]
pub(super) type Stream = ipc::Pipe;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    key: String,
    address: String,
    request: Uuid,
    response: Uuid,
}

fn key(scope: &str, session: &str) -> String {
    let digest = Sha256::digest(format!("kuru.control.v1\0{scope}\0{session}").as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(super) struct Endpoint {
    listener: ipc::PrivateServiceListener,
    record: Arc<Record>,
    publication: PublicationGuard,
}

struct PublicationGuard {
    directory: Directory,
    name: String,
    file: Option<File>,
}

impl PublicationGuard {
    fn retire(&mut self) -> Result<()> {
        if let Some(file) = self.file.take() {
            self.directory.remove_file(OsStr::new(&self.name), file)?;
        }
        Ok(())
    }
}

impl Drop for PublicationGuard {
    fn drop(&mut self) {
        let _ = self.retire();
    }
}

impl Endpoint {
    pub(super) fn bind(data: &Directory, scope: &str, session: &str) -> Result<Self> {
        data.revalidate()?;
        let key = key(scope, session);
        let directory = Directory::ensure_private(&data.path().join("control"))?;
        data.revalidate()?;
        #[cfg(unix)]
        let (listener, address) = {
            let short = ipc::prepare_short_directory(&key[..24])?;
            let address = format!("c-{}", Uuid::new_v4().simple());
            let listener = ipc::PrivateServiceListener::bind_at(short, OsStr::new(&address))?;
            (listener, address)
        };
        #[cfg(windows)]
        let (listener, address) = {
            let listener = ipc::PrivateServiceListener::bind()?;
            let address = listener.address().to_string_lossy().into_owned();
            (listener, address)
        };
        let record = Arc::new(Record {
            key: key.clone(),
            address,
            request: Uuid::new_v4(),
            response: Uuid::new_v4(),
        });
        let tmp = format!(".stage-{}", Uuid::new_v4().simple());
        let name = format!("{key}.json");
        let mut file = directory.create_new(OsStr::new(&tmp))?;
        let result = (|| -> Result<()> {
            file.write_all(&serde_json::to_vec(record.as_ref())?)?;
            file.sync_all()?;
            directory.publish_file(
                &directory,
                OsStr::new(&tmp),
                &file,
                OsStr::new(&name),
                Publication::ReplaceRegular,
            )?;
            Ok(())
        })();
        if let Err(error) = result {
            let _ = directory.remove_file(OsStr::new(&tmp), file);
            return Err(error);
        }
        let publication = PublicationGuard {
            directory,
            name,
            file: Some(file),
        };
        Ok(Self {
            listener,
            record,
            publication,
        })
    }

    pub(super) fn retire(mut self) -> Result<()> {
        self.publication.retire()
    }

    pub(super) async fn accept(&mut self) -> Result<(Stream, Arc<Record>)> {
        #[cfg(unix)]
        let stream = self.listener.accept().await?;
        #[cfg(windows)]
        let stream = loop {
            match self.listener.accept(TIMEOUT).await {
                Ok(stream) => break stream,
                Err(error) if error.kind() == std::io::ErrorKind::TimedOut => continue,
                Err(error) => return Err(error.into()),
            }
        };
        Ok((stream, self.record.clone()))
    }
}

fn discover(data: &Path, key: &str) -> Result<(Directory, File, Record)> {
    let parent = Directory::open(data, Privacy::OwnerOnly, NameRetention::Pinned)?;
    let directory = Directory::open(
        &data.join("control"),
        Privacy::OwnerOnly,
        NameRetention::Pinned,
    )?;
    parent.revalidate()?;
    let name = format!("{key}.json");
    let file = directory.read(OsStr::new(&name))?;
    let mut bytes = Vec::new();
    (&file).take(4097).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 4096, "invalid control endpoint");
    let record: Record =
        serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("invalid control endpoint"))?;
    ensure!(record.key == key, "control endpoint differs");
    directory.verify(OsStr::new(&name), &file)?;
    Ok((directory, file, record))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Route {
    Control,
    Channel,
}

pub(super) async fn connect(data: PathBuf, scope: &str, session: &str) -> Result<(Input, Output)> {
    dial(data, scope, session, Route::Control).await
}

pub(crate) async fn channel(data: PathBuf, scope: &str, session: &str) -> Result<(Input, Output)> {
    dial(data, scope, session, Route::Channel).await
}

async fn dial(data: PathBuf, scope: &str, session: &str, route: Route) -> Result<(Input, Output)> {
    ensure!(
        !session.is_empty() && session.len() <= 256,
        "invalid session"
    );
    let key = key(scope, session);
    let (directory, file, record) = tokio::task::spawn_blocking(move || discover(&data, &key))
        .await?
        .context("no active control endpoint for this project and session")?;
    #[cfg(unix)]
    let stream = {
        let suffix = record
            .address
            .strip_prefix("c-")
            .context("invalid control socket")?;
        ensure!(
            suffix.len() == 32 && suffix.bytes().all(|b| b.is_ascii_hexdigit()),
            "invalid control socket"
        );
        // blocking-review: Retain the checked socket namespace through the local connection.
        let short = ipc::open_short_directory(&record.key[..24])?;
        tokio::time::timeout(TIMEOUT, ipc::connect(&short, OsStr::new(&record.address))).await??
    };
    #[cfg(windows)]
    let stream = ipc::connect(OsStr::new(&record.address), TIMEOUT).await?;
    // blocking-review: Check discovery identity again before presenting a local secret.
    directory.revalidate()?;
    directory.verify(OsStr::new(&format!("{}.json", record.key)), &file)?;
    drop(file);
    let (mut input, mut output) = io::socket(stream);
    output.send(&record.challenge(route)).await?;
    ensure!(
        authentic(
            input.handshake().await?,
            record.proof(route),
            "/result/proof",
            record.response
        ),
        "control endpoint authentication failed"
    );
    Ok((input, output))
}

// Compare all 16 bytes of the secret. Check the complete envelope
// separately so an extra field or a reflected challenge also fails.
fn authentic(
    mut frame: serde_json::Value,
    expected: serde_json::Value,
    path: &str,
    secret: Uuid,
) -> bool {
    let Some(field) = frame.pointer_mut(path) else {
        return false;
    };
    let Some(actual) = field.as_str().and_then(|text| Uuid::parse_str(text).ok()) else {
        return false;
    };
    let mut different = 0u8;
    for (left, right) in actual.as_bytes().iter().zip(secret.as_bytes()) {
        different |= left ^ right;
    }
    *field = json!(secret);
    frame == expected && different == 0
}

impl Record {
    fn challenge(&self, route: Route) -> serde_json::Value {
        let method = match route {
            Route::Control => "control.authenticate",
            Route::Channel => "channel.authenticate",
        };
        json!({"jsonrpc":"2.0","method":method,"id":0,"params":{"key":self.key,"secret":self.request}})
    }
    fn proof(&self, route: Route) -> serde_json::Value {
        let mut frame = json!({"jsonrpc":"2.0","id":0,"result":{"proof":self.response}});
        if route == Route::Channel {
            frame["result"]["channel"] = json!(1);
        }
        frame
    }
    pub(super) async fn authenticate(
        &self,
        input: &mut Input,
        output: &mut Output,
    ) -> Result<Route> {
        // Select the private route before a relay can forward any user input.
        let frame = input.handshake().await?;
        let route = if frame["method"] == "channel.authenticate" {
            Route::Channel
        } else {
            Route::Control
        };
        ensure!(
            authentic(frame, self.challenge(route), "/params/secret", self.request),
            "control client authentication failed"
        );
        output.send(&self.proof(route)).await?;
        Ok(route)
    }
}

#[cfg(test)]
mod tests {
    use super::super::io::LIMIT;
    use super::*;
    use tokio::io::AsyncWriteExt;
    use tokio::time::timeout;

    #[tokio::test]
    async fn control_authentication_rejects_reflection_replacement_and_long_frames() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let temp = tempfile::tempdir()?;
            let data = Directory::ensure_private(&temp.path().join("private"))?;
            let session = Uuid::new_v4().to_string();
            let mut endpoint = Endpoint::bind(&data, "scope", &session)?;
            let record = &endpoint.record;
            for (challenge, expected) in [
                (Route::Channel, Route::Control),
                (Route::Control, Route::Channel),
            ] {
                ensure!(!authentic(
                    record.challenge(challenge),
                    record.challenge(expected),
                    "/params/secret",
                    record.request
                ));
                ensure!(!authentic(
                    record.proof(challenge),
                    record.proof(expected),
                    "/result/proof",
                    record.response
                ));
            }
            let mut other = record.challenge(Route::Control);
            other["params"]["secret"] = json!(record.response);
            ensure!(!authentic(
                other,
                record.challenge(Route::Control),
                "/params/secret",
                record.request
            ));
            let mut extra = record.proof(Route::Control);
            extra["result"]["extra"] = json!(true);
            ensure!(!authentic(
                extra,
                record.proof(Route::Control),
                "/result/proof",
                record.response
            ));
            let mut wrong = record.proof(Route::Control);
            wrong["result"]["proof"] = json!(record.request);
            ensure!(discover(data.path(), &key("elsewhere", &session)).is_err());
            let fake_server = async {
                let (socket, record) = endpoint.accept().await?;
                let (mut input, mut output) = io::socket(socket);
                ensure!(input.handshake().await? == record.challenge(Route::Control));
                output.send(&wrong).await
            };
            let rejected = async {
                let result = connect(data.path().to_owned(), "scope", &session).await;
                ensure!(
                    result
                        .err()
                        .is_some_and(|e| e.to_string().contains("authentication failed"))
                );
                Ok(())
            };
            timeout(TIMEOUT, async { tokio::try_join!(fake_server, rejected) }).await??;
            let server = async {
                let (socket, record) = endpoint.accept().await?;
                let (mut input, mut output) = io::socket(socket);
                ensure!(record.authenticate(&mut input, &mut output).await? == Route::Control);
                ensure!(input.read().await.is_err());
                Ok::<_, anyhow::Error>(())
            };
            let sender = async {
                let (_input, Output::Local(mut output)) =
                    connect(data.path().to_owned(), "scope", &session).await?
                else {
                    anyhow::bail!("expected a private pipe")
                };
                // Bypass the sender bound to test the actual reader on both platforms.
                output.write_all(&vec![b'a'; LIMIT + 1]).await?;
                Ok(())
            };
            timeout(TIMEOUT, async { tokio::try_join!(server, sender) }).await??;
            // Simulate a stopped process whose publication survived it.
            let old = endpoint.record.clone();
            drop(endpoint.publication.file.take());
            drop(endpoint);
            let next = Endpoint::bind(&data, "scope", &session)?;
            ensure!(next.record.request != old.request && next.record.response != old.response);
            let (_, _, current) = discover(data.path(), &old.key)?;
            ensure!(
                current.request == next.record.request && current.response == next.record.response
            );
            next.retire()?;
            ensure!(discover(data.path(), &key("scope", &session)).is_err());
            Ok(())
        })
        .await
    }
}
