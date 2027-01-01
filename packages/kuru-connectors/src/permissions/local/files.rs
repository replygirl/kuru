//! Only fixed, data-only assets. We store both byte ranges in one private
//! file so a failed second download cannot publish half a model.
use anyhow::{Context, Result, ensure};
use kuru_platform::fs::{
    Directory, FileInfo, FileLock, NameRetention, Privacy, Publication, regular_file_info,
    require_private, seal_private,
};
use reqwest::{Client, Url, redirect::Policy};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsStr,
    fs::File,
    io::{ErrorKind, Read},
    sync::Arc,
    time::Duration,
};
use tokio::io::AsyncWriteExt;

#[cfg(test)]
mod tests;

pub const MODEL: &str = "HuKoTuH/auto-mode-reviewer-0.6b";
/// The offer and the file name change together on either asset update.
pub const REVISION: &str = "review-d86741fd-aeb13307";
pub const DOWNLOAD_BYTES: u64 = (ASSETS[0].len + ASSETS[1].len) as u64;
const LOCK: &str = "model.lock";
const STAGE: &str = "model.partial";

fn hex_digest(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[derive(Clone, Copy)]
struct Asset<'a> {
    url: &'a str,
    len: usize,
    sha256: &'a str,
}
const ASSETS: [Asset<'static>; 2] = [
    Asset {
        url: "https://huggingface.co/HuKoTuH/auto-mode-reviewer-0.6b/resolve/acb9d16e5d3ab06148319b915733efd2281f3929/auto-mode-reviewer-0.6b-Q5_K_M.gguf",
        len: 444420864,
        sha256: "d86741fd34e77a31895d197c707366c7f664b256794f2f3bc69bc29e73ca0270",
    },
    Asset {
        url: "https://huggingface.co/Qwen/Qwen3-0.6B/resolve/c1899de289a04d12100db370d81485cdf75e47ca/tokenizer.json",
        len: 11422654,
        sha256: "aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4",
    },
];

fn distribution(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && url.domain().is_some_and(|d| {
            d == "huggingface.co" || d.ends_with(".huggingface.co") || d.ends_with(".hf.co")
        })
}

fn client() -> Result<Client> {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(45))
        .timeout(Duration::from_secs(1800))
        .redirect(Policy::custom(|r| {
            if r.previous().len() <= 5 && distribution(r.url()) {
                r.follow()
            } else {
                r.stop()
            }
        }))
        .referer(false)
        .retry(reqwest::retry::never())
        .build()
        .context("download client unavailable")
}

#[derive(Clone)]
pub struct ModelFiles(Arc<Directory>);

impl ModelFiles {
    /// The application supplies the user's private model directory after
    /// checking that it is outside tool access and belongs to this user.
    pub fn open(root: &Directory) -> Result<Self> {
        root.revalidate()?;
        let directory = Directory::open(root.path(), Privacy::OwnerOnly, NameRetention::Movable)?;
        ensure!(
            directory.identity() == root.identity(),
            "review model directory changed"
        );
        Ok(Self(Arc::new(directory)))
    }

    fn lock(&self) -> Result<FileLock> {
        let name = OsStr::new(LOCK);
        let lease =
            FileLock::try_exclusive(self.0.lock_file(name)?).context("local model is busy")?;
        self.0.verify(name, lease.file())?;
        Ok(lease)
    }

    fn open_file(&self, name: &str) -> Result<Option<File>> {
        match self.0.read(OsStr::new(name)) {
            Ok(file) => {
                require_private(&file)?;
                Ok(Some(file))
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// A presence hint for the UI. Only verified_bytes admits a model.
    pub fn installed(&self) -> Result<bool> {
        Ok(self.present()?.is_some_and(|i| i.len == DOWNLOAD_BYTES))
    }

    pub(super) fn present(&self) -> Result<Option<FileInfo>> {
        self.open_file(REVISION)?
            .map(|f| Ok(regular_file_info(&f)?))
            .transpose()
    }

    fn discard(&self, name: &str) -> Result<()> {
        if let Some(file) = self.open_file(name)? {
            self.0.remove_file(OsStr::new(name), file)?;
        }
        Ok(())
    }

    pub fn remove(&self) -> Result<()> {
        let _lease = self.lock()?;
        self.discard(STAGE)?;
        self.discard(REVISION)
    }

    pub async fn install(&self, progress: impl Fn(u64) + Send + Sync) -> Result<()> {
        ensure!(
            ASSETS
                .iter()
                .all(|s| Url::parse(s.url).is_ok_and(|url| distribution(&url))),
            "invalid review asset origin"
        );
        self.transfer(&ASSETS, progress).await
    }

    async fn transfer(
        &self,
        assets: &[Asset<'_>; 2],
        progress: impl Fn(u64) + Send + Sync,
    ) -> Result<()> {
        let _lease = self.lock()?;
        self.discard(STAGE)?;
        let stage = Stage::new(&self.0)?;
        let mut file = tokio::fs::File::from_std(stage.file()?.try_clone()?);
        let client = client()?;
        let mut done = 0u64;
        for asset in assets {
            let mut response = client
                .get(asset.url)
                .send()
                .await
                .map_err(|_| anyhow::anyhow!("could not download the local reviewer"))?;
            ensure!(
                response.status() == reqwest::StatusCode::OK
                    && response
                        .content_length()
                        .is_none_or(|len| len == asset.len as u64),
                "unexpected review model response"
            );
            let mut remaining = asset.len;
            let mut digest = Sha256::new();
            while let Some(chunk) = response
                .chunk()
                .await
                .map_err(|_| anyhow::anyhow!("local model download interrupted"))?
            {
                remaining = remaining
                    .checked_sub(chunk.len())
                    .context("local model download too large")?;
                digest.update(&chunk);
                file.write_all(&chunk).await?;
                done += chunk.len() as u64;
                progress(done);
            }
            ensure!(
                remaining == 0 && hex_digest(&digest.finalize()) == asset.sha256,
                "local model integrity check failed"
            );
        }
        file.flush().await?;
        // blocking-review: this is tokio::fs::File, which runs sync_all on its blocking pool.
        file.sync_all().await?;
        drop(file);
        stage.publish(done)
    }

    pub(super) fn load(&self) -> Result<(FileInfo, Vec<u8>)> {
        let _lease = self.lock()?;
        self.verified_bytes(&ASSETS)
    }

    fn verified_bytes(&self, assets: &[Asset<'_>; 2]) -> Result<(FileInfo, Vec<u8>)> {
        let expected = assets[0].len + assets[1].len;
        let file = self
            .open_file(REVISION)?
            .context("local model is not installed")?;
        ensure!(
            regular_file_info(&file)?.len == expected as u64,
            "invalid model length"
        );
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(expected + 1)?;
        (&file)
            .take((expected + 1) as u64)
            .read_to_end(&mut bytes)?;
        self.0.verify(OsStr::new(REVISION), &file)?;
        verify(&bytes, assets)?;
        Ok((regular_file_info(&file)?, bytes))
    }
}

pub(super) fn split(bytes: &[u8]) -> (&[u8], &[u8]) {
    bytes.split_at(ASSETS[0].len)
}

fn verify(bytes: &[u8], assets: &[Asset<'_>; 2]) -> Result<()> {
    ensure!(
        bytes.len() == assets[0].len + assets[1].len,
        "incomplete local model"
    );
    let (weights, tokenizer) = bytes.split_at(assets[0].len);
    for (data, spec) in [weights, tokenizer].into_iter().zip(assets) {
        ensure!(
            hex_digest(&Sha256::digest(data)) == spec.sha256,
            "invalid local model data"
        );
    }
    Ok(())
}

struct Stage<'a> {
    dir: &'a Directory,
    file: Option<File>,
}
impl<'a> Stage<'a> {
    fn new(dir: &'a Directory) -> Result<Self> {
        Ok(Self {
            dir,
            file: Some(dir.create_new(OsStr::new(STAGE))?),
        })
    }
    fn file(&self) -> Result<&File> {
        self.file
            .as_ref()
            .context("model staging file no longer held")
    }
    fn publish(mut self, len: u64) -> Result<()> {
        let file = self.file()?;
        ensure!(
            regular_file_info(file)?.len == len,
            "staged model length mismatch"
        );
        seal_private(file, false)?;
        self.dir.publish_file(
            self.dir,
            OsStr::new(STAGE),
            file,
            OsStr::new(REVISION),
            Publication::ReplaceRegular,
        )?;
        self.file.take();
        Ok(())
    }
}
impl Drop for Stage<'_> {
    fn drop(&mut self) {
        if let Some(file) = self.file.take() {
            let _ = self.dir.remove_file(OsStr::new(STAGE), file);
        }
    }
}
