//! Nonsecret serialization for alias-scoped native MCP credentials.

use std::{
    ffi::OsStr,
    fs::{File, TryLockError},
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use kuru_core::ManifestDigest;
use kuru_platform::{
    fs::{Directory, DirectoryExclusion, NameRetention, Privacy},
    secret::{NativeSecretAccount, NativeSecretStore},
};
use sha2::{Digest, Sha256};
use tokio::time::Instant;

pub(crate) use crate::native_vault::Generation as McpCredentialGeneration;
use crate::{
    mcp_cache::check_state_directory,
    native_vault::{
        Credential as McpCredentialRecord, LogoutRecord, MCP_BYTES as LOGICAL_CREDENTIAL_BYTES,
        Vault,
    },
};

// A continually busy native lock has made no acquisition progress. Give
// up this attempt only. Time never authorizes deleting or breaking a lock.
pub(crate) const LOCK_DEADLINE: Duration = Duration::from_secs(30);
// Pace nonblocking ownership probes.
const LOCK_POLL: Duration = Duration::from_millis(25);
const CREDENTIAL_MAGIC: &[u8; 16] = b"KURU-MCP-OAUTH\0\0";
const CREDENTIAL_VERSION: u8 = 1;
const MAX_CLIENT_ID_BYTES: usize = 2_048;
const MAX_SCOPE_COUNT: usize = 64;
const MAX_SCOPE_BYTES: usize = 256;
const MAX_SECRET_BYTES: usize = 16 * 1_024;

/// App-injected private storage for nonsecret cross-process serialization.
/// Credential bytes remain exclusively in the operating-system secret store.
#[derive(Clone)]
pub struct McpCredentialStore {
    data: PathBuf,
    exclusion: Option<Arc<DirectoryExclusion>>,
    pub(crate) workers: crate::permissions::FileWorkers,
    root: Arc<Directory>,
    project_identity: [u8; 24],
    authority: [u8; 32],
    directory_name: String,
}

impl McpCredentialStore {
    pub fn new(data: &Path, root: Arc<Directory>, authority: ManifestDigest) -> Result<Self> {
        Self::new_inner(data, root, authority, None)
    }

    pub fn new_excluding(
        root: Arc<Directory>,
        authority: ManifestDigest,
        exclusion: Arc<DirectoryExclusion>,
    ) -> Result<Self> {
        let data = exclusion.path().to_owned();
        Self::new_inner(&data, root, authority, Some(exclusion))
    }

    fn new_inner(
        data: &Path,
        root: Arc<Directory>,
        authority: ManifestDigest,
        exclusion: Option<Arc<DirectoryExclusion>>,
    ) -> Result<Self> {
        root.revalidate()?;
        match Directory::open(data, Privacy::OwnerOnly, NameRetention::Movable) {
            Ok(existing) => check_state_directory(&existing, &root, exclusion.as_deref())?,
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error).context("open private MCP credential data directory"),
        }
        let digest = Sha256::digest(root.path().as_os_str().as_encoded_bytes());
        Ok(Self {
            data: data.to_owned(),
            exclusion,
            workers: Default::default(),
            project_identity: root.authority_key(),
            root,
            authority: authority.as_bytes(),
            directory_name: format!("mcp-oauth-{}", hex(&digest)),
        })
    }

    pub(crate) fn binding_authority(&self) -> [u8; 32] {
        self.authority
    }

    pub(crate) fn project_identity(&self) -> [u8; 24] {
        self.project_identity
    }

    pub(crate) async fn acquire(&self, alias: &str) -> Result<McpCredentialLease> {
        self.acquire_digest(account_digest(self, alias), true)
            .await?
            .context("missing MCP credential lock")
    }

    /// A pre-upgrade record carries no volume UUID. Only explicit logout
    /// can address it, using this mount's exact key and the existing lock
    /// in this project and local user's private directory.
    pub(crate) async fn delete_mount_record(&self, alias: &str, binding: [u8; 32]) -> Result<bool> {
        let native = self.root.identity().to_bytes();
        if self.project_identity == native {
            return Ok(false);
        }
        let digest = account_digest_for(self, alias, native);
        let Some(lease) = self.acquire_digest(digest, false).await? else {
            return Ok(false);
        };
        let (lease, Some(record)) = lease.read_locked().await? else {
            return Ok(false);
        };
        let old = McpOAuthCredential::decode(record.secret())?;
        ensure!(
            old.project == native && old.alias == binding,
            "older MCP credential does not match this workspace and alias"
        );
        lease.delete(record.generation()).await?;
        Ok(true)
    }

    #[cfg(all(test, target_os = "macos"))]
    pub(crate) async fn create_mount_fixture(
        &self,
        alias: &str,
        mut credential: McpOAuthCredential,
    ) -> Result<()> {
        let native = self.root.identity().to_bytes();
        ensure!(
            native != self.project_identity,
            "fixture needs a volume UUID"
        );
        credential.project = native;
        self.acquire_digest(account_digest_for(self, alias, native), true)
            .await?
            .context("mount fixture lock was not created")?
            .create(credential.encode()?)
            .await?;
        Ok(())
    }

    async fn acquire_digest(
        &self,
        digest: [u8; 32],
        create: bool,
    ) -> Result<Option<McpCredentialLease>> {
        let name = format!("{}.lock", hex(&digest));
        // Keep synthetic native entries separate even when the host rapidly
        // reuses a project's identity. Exercise the real account and lock
        // derivation before adding this test-only namespace.
        #[cfg(test)]
        let digest = {
            let mut fixture = Sha256::new();
            fixture.update(b"kuru.mcp.oauth.fixture\0");
            fixture.update(self.data.as_os_str().as_encoded_bytes());
            fixture.update(digest);
            fixture.finalize().into()
        };
        let store = self.clone();
        let Some((store, directory, name, file)) = self
            .workers
            .run_blocking(move || {
                store.check_root()?;
                let directory = store.create_directory()?;
                let file = if create {
                    directory.lock_file(OsStr::new(&name))?
                } else {
                    match directory.read_write(OsStr::new(&name)) {
                        Ok(file) => file,
                        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
                        Err(error) => return Err(error.into()),
                    }
                };
                Ok(Some((store, directory, name, file)))
            })
            .await?
        else {
            return Ok(None);
        };
        let started = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) if started.elapsed() < LOCK_DEADLINE => {
                    tokio::time::sleep(LOCK_POLL).await;
                }
                Err(TryLockError::WouldBlock) => {
                    anyhow::bail!("MCP credential operation is busy")
                }
                Err(TryLockError::Error(error)) => {
                    return Err(error).context("lock MCP credential operation");
                }
            }
        }
        self.workers
            .run_blocking(move || {
                directory.verify(OsStr::new(&name), &file)?;
                store.check_root()?;
                Ok(Some(McpCredentialLease {
                    _lock: file,
                    manifest_account: NativeSecretAccount::from_digest(digest),
                    account_seed: digest,
                }))
            })
            .await
    }

    fn check_root(&self) -> Result<()> {
        self.root.revalidate()?;
        ensure!(
            self.root.authority_key() == self.project_identity,
            "MCP credential workspace changed"
        );
        Ok(())
    }

    fn create_directory(&self) -> Result<Directory> {
        let data = Directory::ensure_private(&self.data)
            .context("MCP credential data directory is not owner-private")?;
        check_state_directory(&data, &self.root, self.exclusion.as_deref())?;
        let name = OsStr::new(&self.directory_name);
        match data.create_private_directory(name) {
            Ok(directory) => Ok(directory),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => Directory::open(
                &data.path().join(name),
                Privacy::OwnerOnly,
                NameRetention::Movable,
            )
            .context("open private MCP credential directory"),
            Err(error) => Err(error).context("create private MCP credential directory"),
        }
    }
}

pub(crate) struct McpCredentialLease {
    _lock: File,
    manifest_account: NativeSecretAccount,
    account_seed: [u8; 32],
}

impl McpCredentialLease {
    pub(crate) async fn get(self) -> Result<Option<McpCredentialRecord>> {
        let (_, record) = self.read_locked().await?;
        Ok(record)
    }

    /// Read while returning the same alias lock to a multi-step login, refresh,
    /// or logout flow. If the caller cancels during the native operation, the
    /// blocking worker retains and eventually drops the lock itself.
    pub(crate) async fn read_locked(self) -> Result<(Self, Option<McpCredentialRecord>)> {
        self.with_lock(Vault::read).await
    }

    pub(crate) async fn read_for_logout(self) -> Result<(Self, Option<LogoutRecord>)> {
        self.with_lock(Vault::read_for_logout).await
    }

    async fn with_lock<T: Send + 'static>(
        self,
        read: fn(&mut Vault) -> Result<T>,
    ) -> Result<(Self, T)> {
        let Self {
            _lock,
            manifest_account,
            account_seed,
        } = self;
        let (lock, manifest_account, record) = tokio::task::spawn_blocking(move || {
            let result = read(&mut Vault::new(
                NativeSecretStore::new(),
                manifest_account.clone(),
                account_seed,
            ));
            (_lock, manifest_account, result)
        })
        .await
        .context("native secret operation worker stopped")?;
        Ok((
            Self {
                _lock: lock,
                manifest_account,
                account_seed,
            },
            record?,
        ))
    }

    #[cfg(test)]
    pub(crate) async fn lose_first_chunk(self, generation: McpCredentialGeneration) -> Result<()> {
        native(move |store| {
            let _lock = self._lock;
            Vault::new(store, self.manifest_account, self.account_seed).lose_first_chunk(generation)
        })
        .await
    }

    pub(crate) async fn create(self, secret: Vec<u8>) -> Result<McpCredentialGeneration> {
        let Self {
            _lock,
            manifest_account,
            account_seed,
        } = self;
        native(move |store| {
            let _lock = _lock;
            Vault::new(store, manifest_account, account_seed).create(secret)
        })
        .await
    }

    pub(crate) async fn replace(
        self,
        expected: McpCredentialGeneration,
        secret: Vec<u8>,
    ) -> Result<McpCredentialGeneration> {
        let Self {
            _lock,
            manifest_account,
            account_seed,
        } = self;
        native(move |store| {
            let _lock = _lock;
            Vault::new(store, manifest_account, account_seed).replace(expected, secret)
        })
        .await
    }

    pub(crate) async fn delete(self, expected: McpCredentialGeneration) -> Result<()> {
        let Self {
            _lock,
            manifest_account,
            account_seed,
        } = self;
        native(move |store| {
            let _lock = _lock;
            Vault::new(store, manifest_account, account_seed).delete(expected)
        })
        .await
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum McpRegistrationKind {
    Configured = 1,
    ClientMetadata = 2,
    Dynamic = 3,
}

/// Secret-bearing logical record. Debug and serialization are deliberately
/// absent; the compact codec is the only durable representation.
pub(crate) struct McpOAuthCredential {
    pub(crate) authority: [u8; 32],
    pub(crate) project: [u8; 24],
    pub(crate) alias: [u8; 32],
    pub(crate) resource: [u8; 32],
    pub(crate) issuer: [u8; 32],
    pub(crate) registration: McpRegistrationKind,
    pub(crate) expires_at: u64,
    pub(crate) client_id: String,
    pub(crate) scopes: Vec<String>,
    pub(crate) client_secret: Option<String>,
    pub(crate) access_token: String,
    pub(crate) refresh_token: Option<String>,
}

impl McpOAuthCredential {
    pub(crate) fn encode(&self) -> Result<Vec<u8>> {
        validate_text("client ID", &self.client_id, 1, MAX_CLIENT_ID_BYTES)?;
        ensure!(
            self.scopes.len() <= MAX_SCOPE_COUNT,
            "too many MCP OAuth credential scopes"
        );
        let mut prior = None;
        for scope in &self.scopes {
            validate_text("scope", scope, 1, MAX_SCOPE_BYTES)?;
            ensure!(
                prior.is_none_or(|prior: &String| prior < scope),
                "MCP OAuth credential scopes must be unique and sorted"
            );
            prior = Some(scope);
        }
        validate_optional_secret("client secret", self.client_secret.as_deref())?;
        validate_text("access token", &self.access_token, 1, MAX_SECRET_BYTES)?;
        validate_optional_secret("refresh token", self.refresh_token.as_deref())?;

        let mut bytes = Vec::with_capacity(LOGICAL_CREDENTIAL_BYTES);
        bytes.extend_from_slice(CREDENTIAL_MAGIC);
        bytes.push(CREDENTIAL_VERSION);
        bytes.extend_from_slice(&self.authority);
        bytes.extend_from_slice(&self.project);
        bytes.extend_from_slice(&self.alias);
        bytes.extend_from_slice(&self.resource);
        bytes.extend_from_slice(&self.issuer);
        bytes.push(self.registration as u8);
        bytes.extend_from_slice(&self.expires_at.to_be_bytes());
        encode_text(&mut bytes, &self.client_id)?;
        bytes.push(u8::try_from(self.scopes.len())?);
        for scope in &self.scopes {
            encode_text(&mut bytes, scope)?;
        }
        encode_text(
            &mut bytes,
            self.client_secret.as_deref().unwrap_or_default(),
        )?;
        encode_text(&mut bytes, &self.access_token)?;
        encode_text(
            &mut bytes,
            self.refresh_token.as_deref().unwrap_or_default(),
        )?;
        ensure!(
            bytes.len() <= LOGICAL_CREDENTIAL_BYTES,
            "MCP OAuth credential exceeds its byte bound"
        );
        Ok(bytes)
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(
            !bytes.is_empty() && bytes.len() <= LOGICAL_CREDENTIAL_BYTES,
            "MCP OAuth credential exceeds its byte bound"
        );
        let mut cursor = CredentialCursor::new(bytes);
        ensure!(
            cursor.take(16)? == CREDENTIAL_MAGIC,
            "MCP OAuth credential magic is invalid"
        );
        ensure!(
            cursor.byte()? == CREDENTIAL_VERSION,
            "MCP OAuth credential version is unsupported"
        );
        let authority = cursor.array()?;
        let project = cursor.array()?;
        let alias = cursor.array()?;
        let resource = cursor.array()?;
        let issuer = cursor.array()?;
        let registration = match cursor.byte()? {
            1 => McpRegistrationKind::Configured,
            2 => McpRegistrationKind::ClientMetadata,
            3 => McpRegistrationKind::Dynamic,
            _ => anyhow::bail!("MCP OAuth credential registration kind is invalid"),
        };
        let expires_at = u64::from_be_bytes(cursor.array()?);
        let client_id = cursor.text("client ID", 1, MAX_CLIENT_ID_BYTES)?;
        let scope_count = usize::from(cursor.byte()?);
        ensure!(
            scope_count <= MAX_SCOPE_COUNT,
            "too many MCP OAuth credential scopes"
        );
        let mut scopes = Vec::with_capacity(scope_count);
        for _ in 0..scope_count {
            scopes.push(cursor.text("scope", 1, MAX_SCOPE_BYTES)?);
        }
        let client_secret = cursor.optional_text("client secret", MAX_SECRET_BYTES)?;
        let access_token = cursor.text("access token", 1, MAX_SECRET_BYTES)?;
        let refresh_token = cursor.optional_text("refresh token", MAX_SECRET_BYTES)?;
        ensure!(
            cursor.remaining().is_empty(),
            "MCP OAuth credential has trailing bytes"
        );
        let credential = Self {
            authority,
            project,
            alias,
            resource,
            issuer,
            registration,
            expires_at,
            client_id,
            scopes,
            client_secret,
            access_token,
            refresh_token,
        };
        ensure!(
            credential.encode()? == bytes,
            "MCP OAuth credential encoding is not canonical"
        );
        Ok(credential)
    }
}

struct CredentialCursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> CredentialCursor<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let end = self
            .offset
            .checked_add(count)
            .context("MCP OAuth credential length overflow")?;
        let value = self
            .bytes
            .get(self.offset..end)
            .context("MCP OAuth credential is truncated")?;
        self.offset = end;
        Ok(value)
    }

    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into()?)
    }

    fn text(&mut self, kind: &str, minimum: usize, maximum: usize) -> Result<String> {
        let length = usize::from(u16::from_be_bytes(self.array()?));
        ensure!(
            (minimum..=maximum).contains(&length),
            "MCP OAuth credential {kind} exceeds its bound"
        );
        let value = std::str::from_utf8(self.take(length)?)
            .with_context(|| format!("MCP OAuth credential {kind} is not UTF-8"))?
            .to_owned();
        Ok(value)
    }

    fn optional_text(&mut self, kind: &str, maximum: usize) -> Result<Option<String>> {
        let length = usize::from(u16::from_be_bytes(self.array()?));
        ensure!(
            length <= maximum,
            "MCP OAuth credential {kind} exceeds its bound"
        );
        if length == 0 {
            return Ok(None);
        }
        Ok(Some(
            std::str::from_utf8(self.take(length)?)
                .with_context(|| format!("MCP OAuth credential {kind} is not UTF-8"))?
                .to_owned(),
        ))
    }

    fn remaining(&self) -> &'a [u8] {
        &self.bytes[self.offset..]
    }
}

fn validate_text(kind: &str, value: &str, minimum: usize, maximum: usize) -> Result<()> {
    ensure!(
        (minimum..=maximum).contains(&value.len()),
        "MCP OAuth credential {kind} exceeds its bound"
    );
    Ok(())
}

fn validate_optional_secret(kind: &str, value: Option<&str>) -> Result<()> {
    if let Some(value) = value {
        validate_text(kind, value, 1, MAX_SECRET_BYTES)?;
    }
    Ok(())
}

fn encode_text(bytes: &mut Vec<u8>, value: &str) -> Result<()> {
    bytes.extend_from_slice(&u16::try_from(value.len())?.to_be_bytes());
    bytes.extend_from_slice(value.as_bytes());
    Ok(())
}

async fn native<T: Send + 'static>(
    operation: impl FnOnce(NativeSecretStore) -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(move || operation(NativeSecretStore::new()))
        .await
        .context("native secret operation worker stopped")?
}

fn account_digest(store: &McpCredentialStore, alias: &str) -> [u8; 32] {
    account_digest_for(store, alias, store.project_identity)
}

fn account_digest_for(store: &McpCredentialStore, alias: &str, project: [u8; 24]) -> [u8; 32] {
    let mut digest = Sha256::new();
    if let Some(leaf) = store
        .exclusion
        .as_deref()
        .filter(|leaf| leaf.path() != leaf.excluded_tree())
    {
        // A named local user owns a separate private leaf and lock. Bind
        // both the manifest and its chunks to that same account boundary.
        let path = leaf.path().as_os_str().as_encoded_bytes();
        digest.update(b"kuru.mcp.oauth.local-user.v1\0");
        digest.update((path.len() as u64).to_be_bytes());
        digest.update(path);
    } else {
        // Preserve accounts created before local profile selection.
        digest.update(b"kuru.mcp.oauth.account.v1\0");
    }
    digest.update(project);
    digest.update((alias.len() as u64).to_be_bytes());
    digest.update(alias.as_bytes());
    digest.finalize().into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuru_core::{ConfigSnapshot, InvocationOverrides};

    fn maximum_credential() -> McpOAuthCredential {
        let scopes = (0..MAX_SCOPE_COUNT)
            .map(|index| {
                let prefix = format!("scope-{index:02}-");
                format!("{prefix}{}", "s".repeat(MAX_SCOPE_BYTES - prefix.len()))
            })
            .collect();
        McpOAuthCredential {
            authority: [1; 32],
            project: [2; 24],
            alias: [3; 32],
            resource: [4; 32],
            issuer: [5; 32],
            registration: McpRegistrationKind::Dynamic,
            expires_at: u64::MAX,
            client_id: "c".repeat(MAX_CLIENT_ID_BYTES),
            scopes,
            client_secret: Some("s".repeat(MAX_SECRET_BYTES)),
            access_token: "a".repeat(MAX_SECRET_BYTES),
            refresh_token: Some("r".repeat(MAX_SECRET_BYTES)),
        }
    }

    #[test]
    fn logical_codec_admits_the_exact_protocol_envelope_and_rejects_noncanonical_input() {
        let credential = maximum_credential();
        let encoded = credential.encode().unwrap();
        assert_eq!(encoded.len(), LOGICAL_CREDENTIAL_BYTES);
        let decoded = McpOAuthCredential::decode(&encoded).unwrap();
        assert_eq!(decoded.client_id.len(), MAX_CLIENT_ID_BYTES);
        assert_eq!(decoded.scopes.len(), MAX_SCOPE_COUNT);
        assert_eq!(decoded.access_token.len(), MAX_SECRET_BYTES);
        assert_eq!(decoded.refresh_token.unwrap().len(), MAX_SECRET_BYTES);

        let mut trailing = encoded.clone();
        trailing.push(0);
        assert!(McpOAuthCredential::decode(&trailing).is_err());
        let mut bad_registration = encoded;
        bad_registration[169] = 0;
        assert!(McpOAuthCredential::decode(&bad_registration).is_err());

        let mut unsorted = maximum_credential();
        unsorted.scopes.swap(0, 1);
        assert!(unsorted.encode().is_err());
        let mut oversized = maximum_credential();
        oversized.access_token.push('x');
        assert!(oversized.encode().is_err());
    }

    #[test]
    fn local_users_select_distinct_mcp_accounts_before_fixture_namespacing() -> Result<()> {
        let project = tempfile::tempdir()?;
        let private = tempfile::tempdir()?;
        let root = Arc::new(Directory::open(
            project.path(),
            Privacy::Inherited,
            NameRetention::Pinned,
        )?);
        let snapshot = ConfigSnapshot::parse_with_sources(
            None,
            None,
            project.path(),
            None,
            None,
            None,
            &[],
            InvocationOverrides::default(),
        )?;
        let authority = snapshot.manifest().full_digest();
        let data = private.path().join("data");
        let open = |exclusion| {
            McpCredentialStore::new_excluding(root.clone(), authority, Arc::new(exclusion))
        };
        let named = |name: &str| -> Result<_> {
            let leaf = data.join("kuru.ids").join(name);
            open(DirectoryExclusion::covering(&leaf, &data)?)
        };
        let default = open(DirectoryExclusion::new(&data)?)?;
        let original = McpCredentialStore::new(&data, root.clone(), authority)?;
        let account = |store: &McpCredentialStore| account_digest(store, "calendar");
        let robin = named("u-robin")?;
        let legacy: [u8; 32] = Sha256::new()
            .chain_update(b"kuru.mcp.oauth.account.v1\0")
            .chain_update(root.authority_key())
            .chain_update(8_u64.to_be_bytes())
            .chain_update(b"calendar")
            .finalize()
            .into();
        assert_eq!(account(&default), legacy);
        assert_eq!(account(&default), account(&original));
        assert_eq!(account(&robin), account(&named("u-robin")?));
        assert_ne!(account(&robin), account(&named("u-ash")?));
        assert_ne!(account(&robin), account(&default));
        assert_ne!(account(&robin), account_digest(&robin, "tasks"));
        assert!(!data.exists());
        Ok(())
    }

    #[tokio::test]
    async fn lock_is_project_alias_bound_and_serializes_without_secret_bytes() {
        let project = tempfile::tempdir().unwrap();
        let private = tempfile::tempdir().unwrap();
        let private_parent =
            Directory::open(private.path(), Privacy::Inherited, NameRetention::Movable).unwrap();
        let data = private_parent
            .create_private_directory(OsStr::new("data"))
            .unwrap();
        let root = Arc::new(
            Directory::open(project.path(), Privacy::Inherited, NameRetention::Pinned).unwrap(),
        );
        let snapshot = ConfigSnapshot::parse_with_sources(
            None,
            None,
            project.path(),
            None,
            None,
            None,
            &[],
            InvocationOverrides::default(),
        )
        .unwrap();
        let store = Arc::new(
            McpCredentialStore::new(data.path(), root, snapshot.manifest().full_digest()).unwrap(),
        );
        let held = store.acquire("first").await.unwrap();
        // Simulate a reused project identity while two fixture roots exist.
        let other = private_parent
            .create_private_directory(OsStr::new("other"))
            .unwrap();
        let open = |path: &Path| {
            McpCredentialStore::new(path, store.root.clone(), snapshot.manifest().full_digest())
                .unwrap()
        };
        let second = open(other.path()).acquire("first").await.unwrap();
        assert!(held.manifest_account != second.manifest_account);
        drop(second);
        tokio::time::pause();
        let start = Instant::now();
        let error = store.acquire("first").await.err().unwrap();
        assert!(error.to_string().contains("busy"));
        assert!(start.elapsed() >= LOCK_DEADLINE);
        tokio::time::resume();
        let other_alias = store.acquire("second").await.unwrap();
        drop(other_alias);
        // The first poll now starts a worker. Observe actual contention on
        // the same alias instead of inferring it from that pending poll.
        let digest = account_digest(&store, "first");
        let probe = store
            .create_directory()
            .unwrap()
            .lock_file(OsStr::new(&format!("{}.lock", hex(&digest))))
            .unwrap();
        assert!(matches!(probe.try_lock(), Err(TryLockError::WouldBlock)));
        drop(probe);
        let contender = store.acquire("first");
        tokio::pin!(contender);
        assert!(futures::poll!(contender.as_mut()).is_pending());
        store.workers.drain().await;
        assert!(futures::poll!(contender.as_mut()).is_pending());
        let expected = held.manifest_account.clone();
        drop(held);
        let acquired = contender.await.unwrap();
        drop(acquired);
        let reopened = open(data.path()).acquire("first").await.unwrap();
        assert!(reopened.manifest_account == expected);
        drop(reopened);

        let lock_directory = data.path().join(&store.directory_name);
        let entries = std::fs::read_dir(lock_directory)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect::<Vec<_>>();
        assert_eq!(entries.len(), 2);
        for entry in entries {
            let bytes = std::fs::read(entry).unwrap();
            assert!(bytes.is_empty());
        }
    }
}
