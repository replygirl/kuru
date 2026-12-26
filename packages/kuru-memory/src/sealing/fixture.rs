//! Test-build enrollment keeps the synthetic key inside the installed
//! executable. Desktop keychains can bind access to that executable's signer.
use std::{
    ffi::{OsStr, OsString},
    path::PathBuf,
    sync::OnceLock,
};

use anyhow::{Context, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use kuru_platform::secret::NativeSecretStore;

use super::{
    DirectoryKey, KeyRefusal, Keys, LOCK, NameRetention, NativeSecretAccount,
    NativeSecretErrorKind, NativeSecretGeneration, NativeSecretRecord, Privacy, Result, Retained,
    Uuid, WARNING, authorize, files,
};
use sha2::{Digest, Sha256};

pub const ENV: &str = "KURU_TEST_ISOLATED_MEMORY_KEYS";

pub(crate) fn enabled() -> bool {
    std::env::var_os(ENV).as_deref() == Some(OsStr::new("1"))
}

pub(super) struct Fixture(OnceLock<(NativeSecretAccount, NativeSecretGeneration)>);
pub(super) static KEYS: Fixture = Fixture(OnceLock::new());

impl Keys for Fixture {
    fn read(&self, account: &NativeSecretAccount) -> Result<NativeSecretRecord> {
        NativeSecretStore::memory_fixture()
            .get(account)
            .map_err(|error| error.kind().into())
    }

    fn install(&self, account: &NativeSecretAccount, record: &NativeSecretRecord) -> Result<()> {
        if self.0.get().is_some() {
            return Err(KeyRefusal::Changed);
        }
        NativeSecretStore::memory_fixture()
            .create(account, record)
            .map_err(|error| KeyRefusal::from(error.kind()))?;
        self.0
            .set((account.clone(), record.generation()))
            .map_err(|_| KeyRefusal::Changed)
    }
}

fn receipt(id: super::KeyId, generation: NativeSecretGeneration) -> String {
    URL_SAFE_NO_PAD.encode(
        Sha256::new()
            .chain_update(id.0)
            .chain_update(generation.as_bytes())
            .finalize(),
    )
}

/// Enroll in a new fixture directory or remove only the exact enrolled
/// generation. The only output is a digest of two nonsecret identifiers.
pub async fn invoke(mut args: impl Iterator<Item = OsString>) -> anyhow::Result<()> {
    ensure!(enabled(), "fixture key service disabled");
    let path = PathBuf::from(args.next().context("missing fixture root")?);
    let expected = args.next();
    ensure!(
        path.is_absolute() && path.file_name() == Some(OsStr::new("data")) && args.next().is_none(),
        "invalid fixture arguments"
    );
    tokio::task::spawn_blocking(move || {
        let store = NativeSecretStore::memory_fixture();
        if let Some(proof) = expected {
            let data = files::directory(&path)?;
            let retained = Retained::inspect(&data)?.context("missing fixture marker")?;
            let id = retained.marker.id;
            let account = NativeSecretAccount::from_digest(id.0);
            let generation = store.get(&account)?.generation();
            ensure!(
                retained.marker.confirmed && proof == OsStr::new(&receipt(id, generation)),
                "fixture key changed"
            );
            let stale = NativeSecretGeneration::new(*Uuid::new_v4().as_bytes())?;
            ensure!(
                stale != generation
                    && store
                        .delete(&account, stale)
                        .is_err_and(|e| e.kind() == NativeSecretErrorKind::Stale),
                "fixture stale deletion check failed"
            );
            store.delete(&account, generation)?;
            ensure!(
                store
                    .get(&account)
                    .is_err_and(|e| e.kind() == NativeSecretErrorKind::NotFound),
                "fixture key still present"
            );
            return Ok(());
        }

        let parent = files::parent(&path, Privacy::Inherited, NameRetention::Movable)?;
        let data = parent.create_private_directory(OsStr::new("data"))?;
        let lock = data.lock_file(OsStr::new(LOCK))?;
        lock.try_lock()?;
        let result = authorize(
            &data,
            &lock,
            &KEYS,
            Some(Box::new(|warning, recovery| {
                warning == WARNING && DirectoryKey::from_recovery(recovery).is_ok()
            })),
        );
        files::release_lock(lock);
        match result {
            Ok(key) => {
                let (_, generation) = KEYS.0.get().context("no new key enrolled")?;
                println!("{}", receipt(key.id(), *generation));
                Ok(())
            }
            Err(error) => {
                if let Some((account, generation)) = KEYS.0.get() {
                    let _ = store.delete(account, *generation);
                }
                Err(error.into())
            }
        }
    })
    .await?
}
