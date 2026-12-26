//! A retained directory authorizes creation. Existing stores and backups
//! carry their own public key identity and need no creation authority.
use std::{error::Error, ffi::OsStr, fmt, fs::File, sync::Arc, time::Duration};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use kuru_core::MemoryConfig;
use kuru_platform::{
    fs::{Directory, NameRetention, Privacy},
    secret::{
        NativeMemoryKeys, NativeSecretAccount, NativeSecretErrorKind, NativeSecretGeneration,
        NativeSecretRecord,
    },
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::{files, store};

mod access;
#[cfg(feature = "test-support")]
pub(crate) mod fixture;
pub(crate) mod history;
mod values;
pub(crate) use access::Access;
pub(crate) use values::{Cell, Descriptor, Values};

const LOCK: &str = "sealing.lock";
const ROOT: &str = "sealing";
const RECORD: &str = "key.json";
const PREFIX: &str = "kuru1-";
pub(crate) const RECOVERY_BYTES: usize = PREFIX.len() + 43;
const WARNING: &str = "Save this recovery key for all sealed memory in this data directory. Losing both this key and the keychain entry loses the memory.";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyRefusal {
    NotSealed,
    Missing,
    Denied,
    Unavailable,
    Wrong,
    Changed,
    Unconfirmed,
    Busy,
}

impl fmt::Display for KeyRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotSealed => "recovery requires an existing sealed project or backup. Check the selected project or open it without recovery",
            Self::Missing => "memory key missing from the keychain. Use the saved recovery key to open existing memory",
            Self::Denied => "keychain access denied. Unlock or authorize the keychain, or open existing memory with the recovery key",
            Self::Unavailable => "native key storage unavailable. Restore keychain service, or use the recovery key for existing memory",
            Self::Wrong => "memory key does not match. Use the recovery key saved for the original data directory",
            Self::Changed => "memory key record damaged or changed. Check the original data directory before retrying",
            Self::Unconfirmed => "first sealing requires an interactive session. Save and acknowledge the recovery key before continuing",
            Self::Busy => "another process may be setting up memory sealing. Finish that step and retry",
        })
    }
}

impl Error for KeyRefusal {}

/// A type tag in the independently checked SQL origin prevents a dropped
/// descriptor alone from making a sealed image look like plaintext. The
/// descriptor's authenticated binding still gates access to every value.
pub(crate) fn sql_instance() -> String {
    uuid::Builder::from_bytes(Uuid::new_v4().into_bytes())
        .with_version(uuid::Version::Custom)
        .into_uuid()
        .to_string()
}

pub(crate) fn check_origin(instance: &str, descriptor: Option<&Descriptor>) -> anyhow::Result<()> {
    anyhow::ensure!(
        (Uuid::parse_str(instance)?.get_version() == Some(uuid::Version::Custom))
            == descriptor.is_some(),
        KeyRefusal::Changed
    );
    if let Some(descriptor) = descriptor {
        descriptor.check()?;
    }
    Ok(())
}

impl From<NativeSecretErrorKind> for KeyRefusal {
    fn from(value: NativeSecretErrorKind) -> Self {
        match value {
            NativeSecretErrorKind::NotFound => Self::Missing,
            NativeSecretErrorKind::Denied | NativeSecretErrorKind::Locked => Self::Denied,
            NativeSecretErrorKind::Unavailable => Self::Unavailable,
            NativeSecretErrorKind::Corrupt => Self::Wrong,
            NativeSecretErrorKind::Stale => Self::Changed,
        }
    }
}

type Result<T> = std::result::Result<T, KeyRefusal>;

/// A provider sees only the exact identity of this immutable native record.
/// There is no key rotation, overwrite or deletion operation here.
trait Keys: Send + Sync + 'static {
    fn read(&self, account: &NativeSecretAccount) -> Result<NativeSecretRecord>;
    fn install(&self, account: &NativeSecretAccount, record: &NativeSecretRecord) -> Result<()>;
}

impl Keys for NativeMemoryKeys {
    fn read(&self, account: &NativeSecretAccount) -> Result<NativeSecretRecord> {
        self.get(account).map_err(|error| error.kind().into())
    }

    fn install(&self, account: &NativeSecretAccount, record: &NativeSecretRecord) -> Result<()> {
        self.create(account, record)
            .map_err(|error| error.kind().into())
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
struct KeyId([u8; 32]);

pub(crate) struct DirectoryKey(Zeroizing<[u8; 32]>);

impl DirectoryKey {
    pub(crate) fn store(&self, instance: &str, scope: &str) -> anyhow::Result<Values> {
        Values::create(self, instance, scope)
    }
}

impl fmt::Debug for DirectoryKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DirectoryKey([redacted])")
    }
}

impl DirectoryKey {
    fn id(&self) -> KeyId {
        KeyId(
            Sha256::new()
                .chain_update(b"kuru.memory.directory-key.v1\0")
                .chain_update(self.0.as_slice())
                .finalize()
                .into(),
        )
    }

    fn create(keys: &impl Keys) -> Result<Self> {
        let mut key = Self(Zeroizing::new([0; 32]));
        getrandom::fill(key.0.as_mut_slice()).map_err(|_| KeyRefusal::Unavailable)?;
        let id = key.id();
        let generation = NativeSecretGeneration::new(*Uuid::new_v4().as_bytes())
            .map_err(|_| KeyRefusal::Unavailable)?;
        let record = NativeSecretRecord::new(generation, key.0.to_vec())
            .map_err(|_| KeyRefusal::Unavailable)?;
        let account = NativeSecretAccount::from_digest(id.0);
        keys.install(&account, &record)?;
        // Check the bounded native record again before exposing a recovery key.
        if keys.read(&account)? != record {
            return Err(KeyRefusal::Wrong);
        }
        Ok(key)
    }

    fn from_recovery(text: &str) -> Result<Self> {
        let encoded = text
            .strip_prefix(PREFIX)
            .filter(|_| text.len() == RECOVERY_BYTES)
            .ok_or(KeyRefusal::Wrong)?;
        let mut key = Self(Zeroizing::new([0; 32]));
        URL_SAFE_NO_PAD
            .decode_slice(encoded, key.0.as_mut_slice())
            .map_err(|_| KeyRefusal::Wrong)?;
        Ok(key)
    }

    fn recovery(&self) -> Zeroizing<String> {
        let mut text = Zeroizing::new(String::with_capacity(RECOVERY_BYTES));
        text.push_str(PREFIX);
        URL_SAFE_NO_PAD.encode_string(self.0.as_slice(), &mut text);
        text
    }
}

impl KeyId {
    /// Existing-only read on the owner's blocking worker. A supplied recovery
    /// key takes an independent path, including on a fresh machine.
    fn resolve(
        &self,
        keys: &impl Keys,
        recovery: Option<Zeroizing<String>>,
    ) -> Result<DirectoryKey> {
        let key = if let Some(text) = recovery {
            DirectoryKey::from_recovery(&text)?
        } else {
            let mut key = DirectoryKey(Zeroizing::new([0; 32]));
            let record = keys.read(&NativeSecretAccount::from_digest(self.0))?;
            if record.secret().len() != key.0.len() {
                return Err(KeyRefusal::Wrong);
            }
            key.0.copy_from_slice(record.secret());
            key
        };
        if key.id() != *self {
            return Err(KeyRefusal::Wrong);
        }
        Ok(key)
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Marker {
    version: u8,
    id: KeyId,
    confirmed: bool,
}

struct Retained {
    root: Directory,
    marker: Marker,
}

impl Retained {
    /// Only an absent root is eligible for initial setup. A missing or faulty
    /// record in an existing directory never authorizes a replacement.
    fn inspect(data: &Directory) -> Result<Option<Self>> {
        data.revalidate().map_err(|_| KeyRefusal::Changed)?;
        let root = match files::open_directory(
            &data.path().join(ROOT),
            Privacy::OwnerOnly,
            NameRetention::Pinned,
        ) {
            Ok(root) => root,
            Err(error) if files::is_missing_name(&error) => {
                data.revalidate().map_err(|_| KeyRefusal::Changed)?;
                return Ok(None);
            }
            Err(_) => return Err(KeyRefusal::Changed),
        };
        let file = root
            .read(OsStr::new(RECORD))
            .map_err(|_| KeyRefusal::Changed)?;
        let bytes = files::read_held_then(&root, &root.path().join(RECORD), file, 512, || {})
            .map_err(|_| KeyRefusal::Changed)?;
        let marker: Marker = serde_json::from_slice(&bytes).map_err(|_| KeyRefusal::Changed)?;
        if marker.version != 1 {
            return Err(KeyRefusal::Changed);
        }
        data.revalidate().map_err(|_| KeyRefusal::Changed)?;
        Ok(Some(Self { root, marker }))
    }

    fn publish_pending(data: &Directory, lock: &File, id: KeyId) -> Result<Self> {
        let marker = Marker {
            version: 1,
            id,
            confirmed: false,
        };
        let name = format!(".sealing-{}.new", Uuid::new_v4());
        let stage = data
            .create_private_directory(OsStr::new(&name))
            .map_err(|_| KeyRefusal::Changed)?;
        marker.write(&stage)?;
        data.verify(OsStr::new(LOCK), lock)
            .map_err(|_| KeyRefusal::Changed)?;
        let published = files::move_directory(&stage, &data.path().join(ROOT))
            .map_err(|_| KeyRefusal::Changed)?;
        let current = Self::inspect(data)?.ok_or(KeyRefusal::Changed)?;
        if current.root.identity() != published.identity() || current.marker != marker {
            return Err(KeyRefusal::Changed);
        }
        Ok(current)
    }

    fn check(&self, data: &Directory, lock: &File) -> Result<()> {
        data.verify(OsStr::new(LOCK), lock)
            .map_err(|_| KeyRefusal::Changed)?;
        let current = Self::inspect(data)?.ok_or(KeyRefusal::Changed)?;
        if current.root.identity() != self.root.identity() || current.marker != self.marker {
            return Err(KeyRefusal::Changed);
        }
        Ok(())
    }
}

impl Marker {
    fn write(self, root: &Directory) -> Result<()> {
        let bytes = serde_json::to_vec(&self).map_err(|_| KeyRefusal::Changed)?;
        files::write_in(root, OsStr::new(RECORD), &bytes).map_err(|_| KeyRefusal::Changed)
    }
}

/// Synchronous, local presentation of the loss warning and recovery key.
/// Called on a blocking worker only for a first, unconfirmed enrollment.
pub type RecoveryPresentation = Box<dyn FnOnce(&str, &str) -> bool + Send>;
type Present = RecoveryPresentation;

fn authorize(
    data: &Directory,
    lock: &File,
    keys: &impl Keys,
    present: Option<Present>,
) -> Result<DirectoryKey> {
    data.verify(OsStr::new(LOCK), lock)
        .map_err(|_| KeyRefusal::Changed)?;
    let (mut retained, key) = match Retained::inspect(data)? {
        Some(retained) => {
            if !retained.marker.confirmed && present.is_none() {
                return Err(KeyRefusal::Unconfirmed);
            }
            let key = retained.marker.id.resolve(keys, None)?;
            retained.check(data, lock)?;
            (retained, key)
        }
        None => {
            if present.is_none() {
                return Err(KeyRefusal::Unconfirmed);
            }
            let key = DirectoryKey::create(keys)?;
            let retained = Retained::publish_pending(data, lock, key.id())?;
            (retained, key)
        }
    };

    if !retained.marker.confirmed {
        let present = present.ok_or(KeyRefusal::Unconfirmed)?;
        if !present(WARNING, &key.recovery()) {
            return Err(KeyRefusal::Unconfirmed);
        }
        // Both the name and the native item may change while the user
        // records the key. Never authorize from the pre-prompt check.
        retained.marker.id.resolve(keys, None)?;
        retained.check(data, lock)?;
        retained.marker.confirmed = true;
        retained.marker.write(&retained.root)?;
        retained.check(data, lock)?;
    }
    Ok(key)
}

async fn for_new_seal(
    data: Arc<Directory>,
    keys: impl Keys,
    present: Option<Present>,
) -> Result<DirectoryKey> {
    let owner = data.clone();
    let interactive = present.is_some();
    let lock = tokio::task::spawn_blocking(move || {
        let private = files::directory(owner.path()).map_err(|_| KeyRefusal::Changed)?;
        if private.identity() != owner.identity() {
            return Err(KeyRefusal::Changed);
        }
        if !interactive
            && !Retained::inspect(&owner)?.is_some_and(|current| current.marker.confirmed)
        {
            return Err(KeyRefusal::Unconfirmed);
        }
        owner
            .lock_file(OsStr::new(LOCK))
            .map_err(|_| KeyRefusal::Changed)
    })
    .await
    .map_err(|_| KeyRefusal::Unavailable)??;
    let lock = store::acquire_lock(
        lock,
        Duration::from_secs(MemoryConfig::default().startup_timeout_secs),
    )
    .await
    .map_err(|_| KeyRefusal::Busy)?;
    tokio::task::spawn_blocking(move || {
        let result = authorize(&data, &lock, &keys, present);
        files::release_lock(lock);
        result
    })
    .await
    .map_err(|_| KeyRefusal::Unavailable)?
}

#[cfg(test)]
pub(crate) mod tests;
