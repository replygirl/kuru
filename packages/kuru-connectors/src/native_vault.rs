//! Generation-checked logical credentials. The service chooses the format,
//! bounds and chunk address family. Callers retain their own write lease.
use anyhow::{Context, Result, ensure};
use kuru_platform::secret::{
    MAX_NATIVE_SECRET_BYTES, NativeSecretAccount, NativeSecretError, NativeSecretErrorKind,
    NativeSecretGeneration, NativeSecretRecord, NativeSecretStore,
};
use sha2::{Digest, Sha256};

#[cfg(test)]
mod tests;

pub(crate) const MCP_BYTES: usize = 67_899;
// Three header values of 64 KiB, each of which may double when encoded
// as JSON, plus the admitted account, session, revision and fixed fields.
pub(crate) const SUBSCRIPTION_BYTES: usize = 400 * 1024;
const _: () = assert!(SUBSCRIPTION_BYTES.div_ceil(MAX_NATIVE_SECRET_BYTES) <= u8::MAX as usize);
const MANIFEST_VERSION: u8 = 1;
const DESCRIPTOR_BYTES: usize = 16 + 4 + 32 + 1;
const MANIFEST_HEADER_BYTES: usize = 16 + 2;
const MAX_MANIFEST_BYTES: usize = MANIFEST_HEADER_BYTES + 2 * DESCRIPTOR_BYTES;

#[derive(Clone, Copy, Debug, Default)]
enum Family {
    #[default]
    Mcp,
    Subscription,
}

impl Family {
    const fn magic(self) -> &'static [u8; 16] {
        match self {
            Self::Mcp => b"KURU-MCP-CRED-v1",
            Self::Subscription => b"KURU-GPT-CRED-v1",
        }
    }

    const fn limit(self) -> usize {
        match self {
            Self::Mcp => MCP_BYTES,
            Self::Subscription => SUBSCRIPTION_BYTES,
        }
    }

    const fn chunks(self) -> usize {
        self.limit().div_ceil(MAX_NATIVE_SECRET_BYTES)
    }

    const fn domain(self) -> &'static [u8] {
        match self {
            Self::Mcp => b"kuru.mcp.oauth.chunk.v1\0",
            Self::Subscription => b"kuru.subscription.chunk.v1\0",
        }
    }
}

impl std::fmt::Display for Family {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Mcp => "MCP OAuth",
            Self::Subscription => "ChatGPT",
        })
    }
}

#[derive(Debug)]
pub(crate) struct Changing;

impl std::fmt::Display for Changing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("native credential publication is incomplete or changed")
    }
}

impl std::error::Error for Changing {}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct Generation([u8; 16]);

impl Generation {
    pub(crate) const fn bytes(self) -> [u8; 16] {
        self.0
    }
}

impl std::fmt::Debug for Generation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Generation([opaque])")
    }
}

/// Only explicit logout can retire a known generation without its
/// complete token. A partial record never becomes a usable credential.
pub(crate) struct LogoutRecord {
    pub(crate) generation: Generation,
    pub(crate) secret: Option<Vec<u8>>,
}

pub(crate) struct Credential {
    generation: Generation,
    secret: Vec<u8>,
}

impl Credential {
    pub(crate) const fn generation(&self) -> Generation {
        self.generation
    }

    pub(crate) fn secret(&self) -> &[u8] {
        &self.secret
    }
}

impl std::fmt::Debug for Credential {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Credential")
            .field("generation", &self.generation)
            .field("secret", &"[redacted]")
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ItemError {
    Locked,
    Missing,
    Stale,
    Denied,
    Unavailable,
    Corrupt,
}

pub(crate) trait ItemStore {
    fn subscription(&self) -> bool {
        false
    }
    fn get(
        &mut self,
        account: &NativeSecretAccount,
    ) -> std::result::Result<Option<NativeSecretRecord>, ItemError>;
    fn create(
        &mut self,
        account: &NativeSecretAccount,
        record: &NativeSecretRecord,
    ) -> std::result::Result<(), ItemError>;
    fn replace(
        &mut self,
        account: &NativeSecretAccount,
        expected: NativeSecretGeneration,
        record: &NativeSecretRecord,
    ) -> std::result::Result<(), ItemError>;
    fn delete(
        &mut self,
        account: &NativeSecretAccount,
        expected: NativeSecretGeneration,
    ) -> std::result::Result<(), ItemError>;
}

impl ItemStore for NativeSecretStore {
    fn subscription(&self) -> bool {
        self.is_subscription()
    }
    fn get(
        &mut self,
        account: &NativeSecretAccount,
    ) -> std::result::Result<Option<NativeSecretRecord>, ItemError> {
        match NativeSecretStore::get(self, account) {
            Ok(record) => Ok(Some(record)),
            Err(error) if error.kind() == NativeSecretErrorKind::NotFound => Ok(None),
            Err(error) => Err(map_item_error(&error)),
        }
    }

    fn create(
        &mut self,
        account: &NativeSecretAccount,
        record: &NativeSecretRecord,
    ) -> std::result::Result<(), ItemError> {
        NativeSecretStore::create(self, account, record).map_err(|error| map_item_error(&error))
    }

    fn replace(
        &mut self,
        account: &NativeSecretAccount,
        expected: NativeSecretGeneration,
        record: &NativeSecretRecord,
    ) -> std::result::Result<(), ItemError> {
        NativeSecretStore::replace(self, account, expected, record)
            .map_err(|error| map_item_error(&error))
    }

    fn delete(
        &mut self,
        account: &NativeSecretAccount,
        expected: NativeSecretGeneration,
    ) -> std::result::Result<(), ItemError> {
        NativeSecretStore::delete(self, account, expected).map_err(|error| map_item_error(&error))
    }
}

fn map_item_error(error: &NativeSecretError) -> ItemError {
    item_error(error.kind())
}

fn item_error(kind: NativeSecretErrorKind) -> ItemError {
    match kind {
        NativeSecretErrorKind::NotFound => ItemError::Missing,
        NativeSecretErrorKind::Stale => ItemError::Stale,
        NativeSecretErrorKind::Denied => ItemError::Denied,
        NativeSecretErrorKind::Locked => ItemError::Locked,
        NativeSecretErrorKind::Unavailable => ItemError::Unavailable,
        NativeSecretErrorKind::Corrupt => ItemError::Corrupt,
    }
}

#[derive(Clone, Eq, PartialEq)]
struct Descriptor {
    generation: Generation,
    length: u32,
    digest: [u8; 32],
    chunks: u8,
}

#[derive(Clone, Eq, PartialEq)]
enum Manifest {
    Stable(Descriptor),
    PreparedCreate {
        new: Descriptor,
    },
    PreparedReplace {
        old: Descriptor,
        new: Descriptor,
    },
    CommittedNew {
        new: Descriptor,
        retired: Descriptor,
    },
    CommittedDelete {
        retired: Descriptor,
    },
}

#[derive(PartialEq, Eq)]
struct LoadedManifest {
    native_generation: NativeSecretGeneration,
    state: Manifest,
}

pub(crate) struct Vault<S = NativeSecretStore> {
    family: Family,
    store: S,
    manifest_account: NativeSecretAccount,
    account_seed: [u8; 32],
}

impl<S: ItemStore> Vault<S> {
    pub(crate) fn new(
        store: S,
        manifest_account: NativeSecretAccount,
        account_seed: [u8; 32],
    ) -> Self {
        Self {
            family: if store.subscription() {
                Family::Subscription
            } else {
                Family::Mcp
            },
            store,
            manifest_account,
            account_seed,
        }
    }

    pub(crate) fn read(&mut self) -> Result<Option<Credential>> {
        self.read_checked(true)
    }

    /// A passive inspector never repairs a manifest or returns bytes across
    /// a change of generation. Only a lease holder can request reconciliation.
    pub(crate) fn read_checked(&mut self, repair: bool) -> Result<Option<Credential>> {
        let loaded = if repair {
            self.recover()?
        } else {
            self.load()?
        };
        let Some(manifest) = loaded else {
            return Ok(None);
        };
        let Manifest::Stable(descriptor) = &manifest.state else {
            return Err(Changing.into());
        };
        let secret = self.try_read_chunks(descriptor)?;
        // Another client can retire these chunks while they are being read.
        if !repair && self.load()?.as_ref() != Some(&manifest) {
            return Err(Changing.into());
        }
        let secret =
            secret.with_context(|| format!("{} credential chunks are incomplete", self.family))?;
        Ok(Some(Credential {
            generation: descriptor.generation,
            secret,
        }))
    }

    /// Require the exact stable manifest. A missing chunk can make
    /// ordinary reads stop early. Check the remaining addresses before
    /// authorizing retirement, even those beyond the first gap.
    pub(crate) fn read_for_logout(&mut self) -> Result<Option<LogoutRecord>> {
        let Some(current) = self.recover()? else {
            return Ok(None);
        };
        let Manifest::Stable(descriptor) = current.state else {
            return Err(Changing.into());
        };
        let secret = self.try_read_chunks(&descriptor)?;
        if secret.is_none() {
            let expected = native_secret_generation(self.family, descriptor.generation)?;
            for index in 0..descriptor.chunks {
                let account =
                    chunk_account(self.family, self.account_seed, descriptor.generation, index);
                if let Some(record) = self.store.get(&account).map_err(|kind| AccessFailure {
                    family: self.family,
                    kind,
                })? {
                    ensure!(record.generation() == expected, Changing);
                }
            }
        }
        Ok(Some(LogoutRecord {
            generation: descriptor.generation,
            secret,
        }))
    }

    pub(crate) fn create(&mut self, secret: Vec<u8>) -> Result<Generation> {
        ensure!(
            self.recover()?.is_none(),
            "{} credential generation changed",
            self.family
        );
        let descriptor = descriptor(self.family, &secret)?;
        let prepared = Manifest::PreparedCreate {
            new: descriptor.clone(),
        };
        let native_generation = native_generation()?;
        let record = manifest_record(self.family, native_generation, &prepared)?;
        self.store
            .create(&self.manifest_account, &record)
            .map_err(|kind| AccessFailure {
                family: self.family,
                kind,
            })?;
        let loaded = LoadedManifest {
            native_generation,
            state: prepared,
        };
        self.write_chunks(&descriptor, &secret)?;
        let loaded = self.transition(loaded, Manifest::Stable(descriptor.clone()))?;
        debug_assert!(matches!(loaded.state, Manifest::Stable(_)));
        Ok(descriptor.generation)
    }

    pub(crate) fn replace(&mut self, expected: Generation, secret: Vec<u8>) -> Result<Generation> {
        let current = self
            .recover()?
            .with_context(|| format!("{} credential does not exist", self.family))?;
        let Manifest::Stable(old) = current.state.clone() else {
            return Err(Changing.into());
        };
        ensure!(
            old.generation == expected,
            "{} credential generation changed",
            self.family
        );
        let new = descriptor(self.family, &secret)?;
        ensure!(
            new.generation != old.generation,
            "{} credential generation changed",
            self.family
        );
        let prepared = self.transition(
            current,
            Manifest::PreparedReplace {
                old: old.clone(),
                new: new.clone(),
            },
        )?;
        self.write_chunks(&new, &secret)?;
        let committed = self.transition(
            prepared,
            Manifest::CommittedNew {
                new: new.clone(),
                retired: old.clone(),
            },
        )?;
        self.remove_chunks(&old)?;
        let stable = self.transition(committed, Manifest::Stable(new.clone()))?;
        debug_assert!(matches!(stable.state, Manifest::Stable(_)));
        Ok(new.generation)
    }

    pub(crate) fn delete(&mut self, expected: Generation) -> Result<()> {
        let current = self
            .recover()?
            .with_context(|| format!("{} credential does not exist", self.family))?;
        let Manifest::Stable(retired) = current.state.clone() else {
            return Err(Changing.into());
        };
        ensure!(
            retired.generation == expected,
            "{} credential generation changed",
            self.family
        );
        let committed = self.transition(
            current,
            Manifest::CommittedDelete {
                retired: retired.clone(),
            },
        )?;
        self.remove_chunks(&retired)?;
        self.store
            .delete(&self.manifest_account, committed.native_generation)
            .map_err(|kind| AccessFailure {
                family: self.family,
                kind,
            })
            .with_context(|| format!("delete {} native manifest", self.family))
    }

    fn load(&mut self) -> Result<Option<LoadedManifest>> {
        let Some(record) =
            self.store
                .get(&self.manifest_account)
                .map_err(|kind| AccessFailure {
                    family: self.family,
                    kind,
                })?
        else {
            return Ok(None);
        };
        Ok(Some(LoadedManifest {
            native_generation: record.generation(),
            state: decode_manifest(self.family, record.secret())?,
        }))
    }

    fn recover(&mut self) -> Result<Option<LoadedManifest>> {
        let Some(mut loaded) = self.load()? else {
            return Ok(None);
        };
        loop {
            loaded = match loaded.state.clone() {
                Manifest::Stable(_) => return Ok(Some(loaded)),
                Manifest::PreparedCreate { new } => {
                    if self.try_read_chunks(&new)?.is_some() {
                        self.transition(loaded, Manifest::Stable(new))?
                    } else {
                        self.remove_tentative_chunks(&new)?;
                        self.store
                            .delete(&self.manifest_account, loaded.native_generation)
                            .map_err(|kind| AccessFailure {
                                family: self.family,
                                kind,
                            })?;
                        return Ok(None);
                    }
                }
                Manifest::PreparedReplace { old, new } => {
                    let _ = self.try_read_chunks(&old)?.with_context(|| {
                        format!("{} rollback credential is incomplete", self.family)
                    })?;
                    if self.try_read_chunks(&new)?.is_some() {
                        self.transition(loaded, Manifest::CommittedNew { new, retired: old })?
                    } else {
                        self.remove_tentative_chunks(&new)?;
                        self.transition(loaded, Manifest::Stable(old))?
                    }
                }
                Manifest::CommittedNew { new, retired } => {
                    let _ = self.try_read_chunks(&new)?.with_context(|| {
                        format!("committed {} credential is incomplete", self.family)
                    })?;
                    self.remove_chunks(&retired)?;
                    self.transition(loaded, Manifest::Stable(new))?
                }
                Manifest::CommittedDelete { retired } => {
                    self.remove_chunks(&retired)?;
                    self.store
                        .delete(&self.manifest_account, loaded.native_generation)
                        .map_err(|kind| AccessFailure {
                            family: self.family,
                            kind,
                        })?;
                    return Ok(None);
                }
            };
        }
    }

    fn transition(&mut self, prior: LoadedManifest, state: Manifest) -> Result<LoadedManifest> {
        let native_generation = native_generation()?;
        let record = manifest_record(self.family, native_generation, &state)?;
        self.store
            .replace(&self.manifest_account, prior.native_generation, &record)
            .map_err(|kind| AccessFailure {
                family: self.family,
                kind,
            })
            .with_context(|| format!("transition {} native manifest", self.family))?;
        Ok(LoadedManifest {
            native_generation,
            state,
        })
    }

    fn write_chunks(&mut self, descriptor: &Descriptor, secret: &[u8]) -> Result<()> {
        for (index, chunk) in secret.chunks(MAX_NATIVE_SECRET_BYTES).enumerate() {
            let account = chunk_account(
                self.family,
                self.account_seed,
                descriptor.generation,
                index as u8,
            );
            let generation = native_secret_generation(self.family, descriptor.generation)?;
            let record = NativeSecretRecord::new(generation, chunk.to_vec())
                .map_err(|_| anyhow::anyhow!("{} credential chunk is invalid", self.family))?;
            match self.store.get(&account).map_err(|kind| AccessFailure {
                family: self.family,
                kind,
            })? {
                None => self
                    .store
                    .create(&account, &record)
                    .map_err(|kind| AccessFailure {
                        family: self.family,
                        kind,
                    })?,
                Some(existing) => ensure!(
                    existing == record,
                    "{} credential chunk changed",
                    self.family
                ),
            }
        }
        ensure!(
            self.try_read_chunks(descriptor)?.as_deref() == Some(secret),
            "{} credential chunk verification failed",
            self.family
        );
        Ok(())
    }

    fn try_read_chunks(&mut self, descriptor: &Descriptor) -> Result<Option<Vec<u8>>> {
        let mut secret = Vec::with_capacity(descriptor.length as usize);
        let generation = native_secret_generation(self.family, descriptor.generation)?;
        for index in 0..descriptor.chunks {
            let account =
                chunk_account(self.family, self.account_seed, descriptor.generation, index);
            let Some(record) = self.store.get(&account).map_err(|kind| AccessFailure {
                family: self.family,
                kind,
            })?
            else {
                return Ok(None);
            };
            if record.generation() != generation {
                return Ok(None);
            }
            secret.extend_from_slice(record.secret());
            if secret.len() > descriptor.length as usize {
                return Ok(None);
            }
        }
        if secret.len() != descriptor.length as usize
            || Sha256::digest(&secret).as_slice() != descriptor.digest
        {
            return Ok(None);
        }
        Ok(Some(secret))
    }

    #[cfg(test)]
    pub(crate) fn lose_first_chunk(&mut self, generation: Generation) -> Result<()> {
        let account = chunk_account(self.family, self.account_seed, generation, 0);
        self.store
            .delete(&account, native_secret_generation(self.family, generation)?)
            .map_err(|kind| AccessFailure {
                family: self.family,
                kind,
            })?;
        Ok(())
    }

    fn remove_chunks(&mut self, descriptor: &Descriptor) -> Result<()> {
        let expected = native_secret_generation(self.family, descriptor.generation)?;
        for index in 0..descriptor.chunks {
            let account =
                chunk_account(self.family, self.account_seed, descriptor.generation, index);
            if let Some(record) = self
                .store
                .get(&account)
                .map_err(|kind| AccessFailure {
                    family: self.family,
                    kind,
                })
                .with_context(|| format!("read retired {} native chunk", self.family))?
            {
                ensure!(
                    record.generation() == expected,
                    "{} retired chunk generation changed",
                    self.family
                );
                self.store
                    .delete(&account, expected)
                    .map_err(|kind| AccessFailure {
                        family: self.family,
                        kind,
                    })
                    .with_context(|| format!("delete retired {} native chunk", self.family))?;
            }
        }
        Ok(())
    }

    /// Roll back a generation that never became authoritative. Exact owned
    /// chunks are removed, while a deterministic-account collision is left
    /// untouched so an unrelated native record cannot strand the manifest in
    /// its prepared state. Committed retirement deliberately uses the strict
    /// `remove_chunks` path above.
    fn remove_tentative_chunks(&mut self, descriptor: &Descriptor) -> Result<()> {
        let expected = native_secret_generation(self.family, descriptor.generation)?;
        for index in 0..descriptor.chunks {
            let account =
                chunk_account(self.family, self.account_seed, descriptor.generation, index);
            let Some(record) = self.store.get(&account).map_err(|kind| AccessFailure {
                family: self.family,
                kind,
            })?
            else {
                continue;
            };
            if record.generation() != expected {
                continue;
            }
            match self.store.delete(&account, expected) {
                Ok(()) | Err(ItemError::Stale | ItemError::Missing) => {}
                Err(error) => {
                    return Err(AccessFailure {
                        family: self.family,
                        kind: error,
                    }
                    .into());
                }
            }
        }
        Ok(())
    }
}

fn descriptor(family: Family, secret: &[u8]) -> Result<Descriptor> {
    ensure!(
        !secret.is_empty() && secret.len() <= family.limit(),
        "{} credential exceeds its byte bound",
        family
    );
    let chunks = secret.len().div_ceil(MAX_NATIVE_SECRET_BYTES);
    ensure!(
        (1..=family.chunks()).contains(&chunks),
        "{} credential chunk count exceeds its bound",
        family
    );
    Ok(Descriptor {
        generation: Generation(random_generation()?),
        length: u32::try_from(secret.len())?,
        digest: Sha256::digest(secret).into(),
        chunks: u8::try_from(chunks)?,
    })
}

fn native_generation() -> Result<NativeSecretGeneration> {
    NativeSecretGeneration::new(random_generation()?)
        .map_err(|_| anyhow::anyhow!("native credential generation is invalid"))
}

fn native_secret_generation(
    family: Family,
    generation: Generation,
) -> Result<NativeSecretGeneration> {
    NativeSecretGeneration::new(generation.0)
        .map_err(|_| anyhow::anyhow!("{} credential generation is invalid", family))
}

fn random_generation() -> Result<[u8; 16]> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).context("operating system randomness is unavailable")?;
    ensure!(
        bytes != [0; 16],
        "operating system returned an invalid generation"
    );
    Ok(bytes)
}

fn chunk_account(
    family: Family,
    seed: [u8; 32],
    generation: Generation,
    index: u8,
) -> NativeSecretAccount {
    let mut digest = Sha256::new();
    digest.update(family.domain());
    digest.update(seed);
    digest.update(generation.0);
    digest.update([index]);
    NativeSecretAccount::from_digest(digest.finalize().into())
}

fn manifest_record(
    family: Family,
    generation: NativeSecretGeneration,
    manifest: &Manifest,
) -> Result<NativeSecretRecord> {
    NativeSecretRecord::new(generation, encode_manifest(family, manifest))
        .map_err(|_| anyhow::anyhow!("{} credential manifest is invalid", family))
}

fn encode_manifest(family: Family, manifest: &Manifest) -> Vec<u8> {
    let (state, descriptors): (u8, &[&Descriptor]) = match manifest {
        Manifest::Stable(current) => (1, &[current]),
        Manifest::PreparedCreate { new } => (2, &[new]),
        Manifest::PreparedReplace { old, new } => (3, &[old, new]),
        Manifest::CommittedNew { new, retired } => (4, &[new, retired]),
        Manifest::CommittedDelete { retired } => (5, &[retired]),
    };
    let mut bytes =
        Vec::with_capacity(MANIFEST_HEADER_BYTES + descriptors.len() * DESCRIPTOR_BYTES);
    bytes.extend_from_slice(family.magic());
    bytes.push(MANIFEST_VERSION);
    bytes.push(state);
    for descriptor in descriptors {
        bytes.extend_from_slice(&descriptor.generation.0);
        bytes.extend_from_slice(&descriptor.length.to_be_bytes());
        bytes.extend_from_slice(&descriptor.digest);
        bytes.push(descriptor.chunks);
    }
    bytes
}

fn decode_manifest(family: Family, bytes: &[u8]) -> Result<Manifest> {
    ensure!(
        bytes.len() >= MANIFEST_HEADER_BYTES && &bytes[..16] == family.magic(),
        "{} credential manifest is invalid",
        family
    );
    ensure!(
        bytes[16] == MANIFEST_VERSION,
        "{} credential manifest version is unsupported",
        family
    );
    let state = bytes[17];
    let expected = if matches!(state, 3 | 4) {
        MAX_MANIFEST_BYTES
    } else {
        MANIFEST_HEADER_BYTES + DESCRIPTOR_BYTES
    };
    ensure!(
        bytes.len() == expected,
        "{} credential manifest length is invalid",
        family
    );
    let first = decode_descriptor(
        family,
        &bytes[MANIFEST_HEADER_BYTES..MANIFEST_HEADER_BYTES + DESCRIPTOR_BYTES],
    )?;
    let second = (expected == MAX_MANIFEST_BYTES)
        .then(|| decode_descriptor(family, &bytes[MANIFEST_HEADER_BYTES + DESCRIPTOR_BYTES..]))
        .transpose()?;
    match (state, second) {
        (1, None) => Ok(Manifest::Stable(first)),
        (2, None) => Ok(Manifest::PreparedCreate { new: first }),
        (3, Some(new)) => Ok(Manifest::PreparedReplace { old: first, new }),
        (4, Some(retired)) => Ok(Manifest::CommittedNew {
            new: first,
            retired,
        }),
        (5, None) => Ok(Manifest::CommittedDelete { retired: first }),
        _ => anyhow::bail!("{} credential manifest state is invalid", family),
    }
}

fn decode_descriptor(family: Family, bytes: &[u8]) -> Result<Descriptor> {
    ensure!(
        bytes.len() == DESCRIPTOR_BYTES,
        "{} credential descriptor is invalid",
        family
    );
    let generation: [u8; 16] = bytes[..16].try_into()?;
    ensure!(
        generation != [0; 16],
        "{} credential generation is invalid",
        family
    );
    let length = u32::from_be_bytes(bytes[16..20].try_into()?);
    let digest = bytes[20..52].try_into()?;
    let chunks = bytes[52];
    ensure!(
        (1..=family.chunks() as u8).contains(&chunks),
        "{} credential chunk count is invalid",
        family
    );
    ensure!(
        (1..=family.limit() as u32).contains(&length),
        "{} credential length is invalid",
        family
    );
    ensure!(
        usize::from(chunks) == (length as usize).div_ceil(MAX_NATIVE_SECRET_BYTES),
        "{} credential chunk count does not match its length",
        family
    );
    Ok(Descriptor {
        generation: Generation(generation),
        length,
        digest,
        chunks,
    })
}
#[derive(Debug)]
pub(crate) struct AccessFailure {
    family: Family,
    pub(crate) kind: ItemError,
}

impl std::error::Error for AccessFailure {}

impl std::fmt::Display for AccessFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let family = self.family;
        match self.kind {
            ItemError::Missing => write!(f, "{family} native credential missing"),
            ItemError::Stale => write!(f, "{family} native credential changed"),
            ItemError::Denied => write!(
                f,
                "native secret store denied the {family} credential operation"
            ),
            ItemError::Locked => {
                write!(f, "native secret store is locked for {family} credentials")
            }
            ItemError::Unavailable => write!(
                f,
                "native secret store is unavailable for {family} credentials"
            ),
            ItemError::Corrupt => write!(f, "native {family} credential record is invalid"),
        }
    }
}
