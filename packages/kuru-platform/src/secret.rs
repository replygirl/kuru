//! Exact Kuru-owned records in the host's native credential facility.
//!
//! The account is an opaque domain-separated digest supplied by the caller.
//! This module never enumerates credentials or accepts caller-defined services.
//! Callers serialize cross-process mutations before using generation checks.

use std::{error::Error, fmt};

use zeroize::Zeroizing;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[derive(Clone, Copy, Default)]
enum Service {
    #[default]
    Mcp,
    Memory,
    Subscription,
    Gateway,
    #[cfg(feature = "test-support")]
    FixtureMemory,
    #[cfg(feature = "test-support")]
    FixtureSubscription,
    #[cfg(feature = "test-support")]
    FixtureGateway,
}

// Shipped builds can enable `test-support`, so it must never change what a
// production service selects. Only fixture constructors reach fixtures.
impl Service {
    const fn is_subscription(self) -> bool {
        match self {
            Self::Subscription => true,
            #[cfg(feature = "test-support")]
            Self::FixtureSubscription => true,
            _ => false,
        }
    }

    const fn is_gateway(self) -> bool {
        match self {
            Self::Gateway => true,
            #[cfg(feature = "test-support")]
            Self::FixtureGateway => true,
            _ => false,
        }
    }

    const fn noninteractive(self) -> bool {
        self.is_subscription() || self.is_gateway()
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Mcp => "io.kuru.mcp.oauth",
            Self::Memory => "io.kuru.memory",
            Self::Subscription => "io.kuru.chatgpt",
            Self::Gateway => "io.kuru.gateway",
            #[cfg(feature = "test-support")]
            Self::FixtureMemory => "io.kuru.fixture.memory",
            #[cfg(feature = "test-support")]
            Self::FixtureSubscription => "io.kuru.fixture.chatgpt",
            #[cfg(feature = "test-support")]
            Self::FixtureGateway => "io.kuru.fixture.gateway",
        }
    }

    const fn magic(self) -> &'static [u8; 16] {
        match self {
            Self::Mcp => b"KURU-MCP-SECRET\0",
            Self::Memory => b"KURU-MEM-SECRET\0",
            Self::Subscription => b"KURU-GPT-SECRET\0",
            Self::Gateway => b"KURU-CHAN-KEY-v1",
            #[cfg(feature = "test-support")]
            Self::FixtureMemory => b"KURU-MEM-TEST-v1",
            #[cfg(feature = "test-support")]
            Self::FixtureSubscription => b"KURU-GPT-TEST-v1",
            #[cfg(feature = "test-support")]
            Self::FixtureGateway => b"KURU-CHAN-FIX-v1",
        }
    }
}

const ACCOUNT_HEX_BYTES: usize = 64;
// Windows Credential Manager is the narrowest supported native backend. Its
// CRED_MAX_CREDENTIAL_BLOB_SIZE is 5 * 512 bytes. The complete encoded item,
// including this module's generation and length envelope, must fit that bound.
const MAX_NATIVE_ITEM_BYTES: usize = 5 * 512;
const ENVELOPE_BYTES: usize = Service::Mcp.magic().len() + 16 + 4;
pub const MAX_NATIVE_SECRET_BYTES: usize = MAX_NATIVE_ITEM_BYTES - ENVELOPE_BYTES;

#[derive(Clone, Eq, PartialEq)]
pub struct NativeSecretAccount(String);

impl NativeSecretAccount {
    pub fn new(value: String) -> Result<Self, NativeSecretError> {
        if value.len() != ACCOUNT_HEX_BYTES
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(NativeSecretError::new(NativeSecretErrorKind::Corrupt));
        }
        Ok(Self(value))
    }

    pub fn from_digest(digest: [u8; 32]) -> Self {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut value = String::with_capacity(ACCOUNT_HEX_BYTES);
        for byte in digest {
            value.push(char::from(HEX[usize::from(byte >> 4)]));
            value.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
        Self(value)
    }

    fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for NativeSecretAccount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("NativeSecretAccount([opaque])")
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct NativeSecretGeneration([u8; 16]);

impl NativeSecretGeneration {
    pub fn new(bytes: [u8; 16]) -> Result<Self, NativeSecretError> {
        if bytes == [0; 16] {
            return Err(NativeSecretError::new(NativeSecretErrorKind::Corrupt));
        }
        Ok(Self(bytes))
    }

    pub const fn as_bytes(self) -> [u8; 16] {
        self.0
    }
}

impl fmt::Debug for NativeSecretGeneration {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("NativeSecretGeneration([opaque])")
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct NativeSecretRecord {
    generation: NativeSecretGeneration,
    secret: Zeroizing<Vec<u8>>,
}

impl NativeSecretRecord {
    pub fn new(
        generation: NativeSecretGeneration,
        secret: Vec<u8>,
    ) -> Result<Self, NativeSecretError> {
        let secret = Zeroizing::new(secret);
        if secret.is_empty() || secret.len() > MAX_NATIVE_SECRET_BYTES {
            return Err(NativeSecretError::new(NativeSecretErrorKind::Corrupt));
        }
        Ok(Self { generation, secret })
    }

    pub const fn generation(&self) -> NativeSecretGeneration {
        self.generation
    }

    pub fn secret(&self) -> &[u8] {
        &self.secret
    }
}

impl fmt::Debug for NativeSecretRecord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NativeSecretRecord")
            .field("generation", &self.generation)
            .field("secret", &"[redacted]")
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeSecretErrorKind {
    NotFound,
    Stale,
    Locked,
    Denied,
    Unavailable,
    Corrupt,
}

#[derive(Debug)]
pub struct NativeSecretError {
    kind: NativeSecretErrorKind,
}

impl NativeSecretError {
    const fn new(kind: NativeSecretErrorKind) -> Self {
        Self { kind }
    }

    pub const fn kind(&self) -> NativeSecretErrorKind {
        self.kind
    }
}

impl fmt::Display for NativeSecretError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self.kind {
            NativeSecretErrorKind::NotFound => "native secret record was not found",
            NativeSecretErrorKind::Stale => "native secret record generation changed",
            NativeSecretErrorKind::Locked => "native secret store is locked",
            NativeSecretErrorKind::Denied => "native secret store denied the operation",
            NativeSecretErrorKind::Unavailable => "native secret store is unavailable",
            NativeSecretErrorKind::Corrupt => "native secret record is invalid",
        })
    }
}

impl Error for NativeSecretError {}

/// Kuru memory keys use their own fixed service. They are immutable because
/// another store or an older backup can still require the original key.
pub struct NativeMemoryKeys;

impl NativeMemoryKeys {
    const fn store(&self) -> Store<PlatformBackend> {
        Store::new(PlatformBackend::new(Service::Memory))
    }

    pub fn get(
        &self,
        account: &NativeSecretAccount,
    ) -> Result<NativeSecretRecord, NativeSecretError> {
        self.store().get(account)
    }

    pub fn create(
        &self,
        account: &NativeSecretAccount,
        record: &NativeSecretRecord,
    ) -> Result<(), NativeSecretError> {
        self.store().create(account, record)
    }
}

pub struct NativeSecretStore {
    store: Store<PlatformBackend>,
}

impl NativeSecretStore {
    /// A separate native service for installed-executable acceptance tests.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub const fn memory_fixture() -> Self {
        Self {
            store: Store::new(PlatformBackend::new(Service::FixtureMemory)),
        }
    }

    pub const fn new() -> Self {
        Self {
            store: Store::new(PlatformBackend::new(Service::Mcp)),
        }
    }

    /// Open the fixed subscription service. Only a missing host facility
    /// yields None. Failure to access a configured service is always an error.
    /// A caller with a previous native binding must reject either outcome.
    pub fn subscription() -> Result<Option<Self>, NativeSecretError> {
        Self::open_desktop(Service::Subscription)
    }

    /// Persistent messaging credentials require the dedicated native
    /// facility. Absence can never opt a caller into plaintext storage.
    pub fn gateway() -> Result<Self, NativeSecretError> {
        Self::open_desktop(Service::Gateway)?
            .ok_or_else(|| NativeSecretError::new(NativeSecretErrorKind::Unavailable))
    }

    /// A separate native service for synthetic messaging credentials.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn gateway_fixture() -> Result<Self, NativeSecretError> {
        Self::open_desktop(Service::FixtureGateway)?
            .ok_or_else(|| NativeSecretError::new(NativeSecretErrorKind::Unavailable))
    }

    /// A separate native service for synthetic subscription sign-ins.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn subscription_fixture() -> Result<Option<Self>, NativeSecretError> {
        Self::open_desktop(Service::FixtureSubscription)
    }

    fn open_desktop(service: Service) -> Result<Option<Self>, NativeSecretError> {
        #[cfg(target_os = "linux")]
        let backend = {
            let Some(desktop) = zbus::block_on(linux::Desktop::open(service))? else {
                return Ok(None);
            };
            PlatformBackend {
                service,
                desktop: Some(desktop),
            }
        };
        #[cfg(target_os = "macos")]
        if !macos::present()? {
            return Ok(None);
        }
        #[cfg(not(target_os = "linux"))]
        let backend = PlatformBackend::new(service);
        Ok(Some(Self {
            store: Store::new(backend),
        }))
    }

    pub const fn is_subscription(&self) -> bool {
        self.store.backend.service.is_subscription()
    }

    pub fn get(
        &self,
        account: &NativeSecretAccount,
    ) -> Result<NativeSecretRecord, NativeSecretError> {
        self.store.get(account)
    }

    pub fn create(
        &self,
        account: &NativeSecretAccount,
        record: &NativeSecretRecord,
    ) -> Result<(), NativeSecretError> {
        self.store.create(account, record)
    }

    pub fn replace(
        &self,
        account: &NativeSecretAccount,
        expected: NativeSecretGeneration,
        record: &NativeSecretRecord,
    ) -> Result<(), NativeSecretError> {
        self.store.replace(account, expected, record)
    }

    pub fn delete(
        &self,
        account: &NativeSecretAccount,
        expected: NativeSecretGeneration,
    ) -> Result<(), NativeSecretError> {
        self.store.delete(account, expected)
    }
}

impl Default for NativeSecretStore {
    fn default() -> Self {
        Self::new()
    }
}

struct Store<B> {
    backend: B,
}

impl<B> Store<B> {
    const fn new(backend: B) -> Self {
        Self { backend }
    }
}

impl<B: Backend> Store<B> {
    fn get(&self, account: &NativeSecretAccount) -> Result<NativeSecretRecord, NativeSecretError> {
        let bytes = Zeroizing::new(self.backend.get(account)?);
        self.backend.service().decode(&bytes)
    }

    fn create(
        &self,
        account: &NativeSecretAccount,
        record: &NativeSecretRecord,
    ) -> Result<(), NativeSecretError> {
        match self.backend.get(account).map(Zeroizing::new) {
            Err(error) if error.kind() == NativeSecretErrorKind::NotFound => {}
            Ok(_) => return Err(NativeSecretError::new(NativeSecretErrorKind::Stale)),
            Err(error) => return Err(error),
        }
        self.write_and_verify(account, None, record)
    }

    fn replace(
        &self,
        account: &NativeSecretAccount,
        expected: NativeSecretGeneration,
        record: &NativeSecretRecord,
    ) -> Result<(), NativeSecretError> {
        let current = self.get(account)?;
        if current.generation != expected || record.generation == expected {
            return Err(NativeSecretError::new(NativeSecretErrorKind::Stale));
        }
        self.write_and_verify(account, Some(expected), record)
    }

    fn delete(
        &self,
        account: &NativeSecretAccount,
        expected: NativeSecretGeneration,
    ) -> Result<(), NativeSecretError> {
        let current = self.get(account)?;
        if current.generation != expected {
            return Err(NativeSecretError::new(NativeSecretErrorKind::Stale));
        }
        self.backend.delete(account, expected)?;
        match self.backend.get(account).map(Zeroizing::new) {
            Err(error) if error.kind() == NativeSecretErrorKind::NotFound => Ok(()),
            Ok(_) => Err(NativeSecretError::new(NativeSecretErrorKind::Stale)),
            Err(error) => Err(error),
        }
    }

    fn write_and_verify(
        &self,
        account: &NativeSecretAccount,
        previous: Option<NativeSecretGeneration>,
        record: &NativeSecretRecord,
    ) -> Result<(), NativeSecretError> {
        let encoded = Zeroizing::new(self.backend.service().encode(record)?);
        self.backend.set(account, previous, &encoded)?;
        if Zeroizing::new(self.backend.get(account)?) != encoded {
            return Err(NativeSecretError::new(NativeSecretErrorKind::Corrupt));
        }
        Ok(())
    }
}

trait Backend {
    fn service(&self) -> Service;
    fn get(&self, account: &NativeSecretAccount) -> Result<Vec<u8>, NativeSecretError>;
    fn set(
        &self,
        account: &NativeSecretAccount,
        previous: Option<NativeSecretGeneration>,
        bytes: &[u8],
    ) -> Result<(), NativeSecretError>;
    fn delete(
        &self,
        account: &NativeSecretAccount,
        previous: NativeSecretGeneration,
    ) -> Result<(), NativeSecretError>;
}

struct PlatformBackend {
    service: Service,
    #[cfg(target_os = "linux")]
    desktop: Option<Box<linux::Desktop>>,
}

// Share the native connection across entries without changing the process-wide
// keyring default. Service and account names must match existing credentials.
fn native_entry(service: &str, account: &str) -> keyring_core::Result<keyring_core::Entry> {
    use std::sync::{Arc, LazyLock};

    #[cfg(target_os = "macos")]
    use apple_native_keyring_store::keychain::Store;
    #[cfg(windows)]
    use windows_native_keyring_store::Store;
    #[cfg(target_os = "linux")]
    use zbus_secret_service_keyring_store::Store;

    static STORE: LazyLock<keyring_core::Result<Arc<keyring_core::CredentialStore>>> =
        LazyLock::new(|| Ok(Store::new()?));
    let store = STORE
        .as_ref()
        .map_err(|_| keyring_core::Error::NoDefaultStore)?;
    keyring_core::Entry::new_in_store(store, service, account)
}

impl PlatformBackend {
    const fn new(service: Service) -> Self {
        Self {
            service,
            #[cfg(target_os = "linux")]
            desktop: None,
        }
    }

    #[cfg(target_os = "linux")]
    fn desktop(&self) -> Result<Option<&linux::Desktop>, NativeSecretError> {
        if !self.service.noninteractive() {
            return Ok(None);
        }
        self.desktop
            .as_deref()
            .map(Some)
            .ok_or_else(|| NativeSecretError::new(NativeSecretErrorKind::Unavailable))
    }

    /// The only way to reach a native entry, so no call can skip `exclusive`.
    fn access<T>(
        &self,
        account: &NativeSecretAccount,
        run: impl FnOnce(&keyring_core::Entry) -> keyring_core::Result<T>,
    ) -> Result<T, NativeSecretError> {
        exclusive(|| {
            let operation = || run(&native_entry(self.service.name(), account.as_str())?);
            #[cfg(target_os = "macos")]
            return macos::access(self.service, operation);
            #[cfg(not(target_os = "macos"))]
            {
                operation().map_err(|error| {
                    #[cfg(windows)]
                    if self.service.noninteractive() {
                        return windows_noninteractive_error(error);
                    }
                    map_keyring_error(error)
                })
            }
        })?
    }
}

impl Backend for PlatformBackend {
    fn service(&self) -> Service {
        self.service
    }

    fn get(&self, account: &NativeSecretAccount) -> Result<Vec<u8>, NativeSecretError> {
        #[cfg(target_os = "linux")]
        if let Some(desktop) = self.desktop()? {
            return zbus::block_on(desktop.get(account));
        }
        self.access(account, keyring_core::Entry::get_secret)
    }

    fn set(
        &self,
        account: &NativeSecretAccount,
        previous: Option<NativeSecretGeneration>,
        bytes: &[u8],
    ) -> Result<(), NativeSecretError> {
        #[cfg(target_os = "linux")]
        if let Some(desktop) = self.desktop()? {
            return zbus::block_on(desktop.set(account, previous, bytes));
        }
        #[cfg(not(target_os = "linux"))]
        let _ = previous;
        self.access(account, |entry| entry.set_secret(bytes))
    }

    fn delete(
        &self,
        account: &NativeSecretAccount,
        previous: NativeSecretGeneration,
    ) -> Result<(), NativeSecretError> {
        #[cfg(target_os = "linux")]
        if let Some(desktop) = self.desktop()? {
            return zbus::block_on(desktop.delete(account, previous));
        }
        #[cfg(not(target_os = "linux"))]
        let _ = previous;
        self.access(account, keyring_core::Entry::delete_credential)
    }
}

#[cfg(windows)]
fn windows_noninteractive_error(error: keyring_core::Error) -> NativeSecretError {
    // windows-native-keyring-store 1.1.0 maps NO_SUCH_LOGON_SESSION alone
    // to NoStorageAccess. Its other Win32 codes have a private wrapper.
    match &error {
        keyring_core::Error::NoStorageAccess(_) => {
            NativeSecretError::new(NativeSecretErrorKind::Locked)
        }
        keyring_core::Error::PlatformFailure(code)
            if code.to_string() == "Windows error code 5" =>
        {
            NativeSecretError::new(NativeSecretErrorKind::Denied)
        }
        _ => map_keyring_error(error),
    }
}

/// Run one native credential call while no other Kuru call can overlap it.
///
/// Callers already serialize changes to one record. Windows also needs calls
/// for different records kept apart, or completed changes can be lost.
fn exclusive<T>(call: impl FnOnce() -> T) -> Result<T, NativeSecretError> {
    #[cfg(windows)]
    let _lock = crate::windows::credential_lock::CredentialLock::acquire()
        .map_err(|_| NativeSecretError::new(NativeSecretErrorKind::Unavailable))?;
    Ok(call())
}

fn map_keyring_error(error: keyring_core::Error) -> NativeSecretError {
    use keyring_core::Error;

    let kind = match error {
        Error::NoEntry => NativeSecretErrorKind::NotFound,
        Error::NoStorageAccess(_) => NativeSecretErrorKind::Denied,
        Error::NoDefaultStore | Error::NotSupportedByStore(_) | Error::PlatformFailure(_) => {
            NativeSecretErrorKind::Unavailable
        }
        Error::BadEncoding(_)
        | Error::BadDataFormat(_, _)
        | Error::BadStoreFormat(_)
        | Error::Ambiguous(_) => NativeSecretErrorKind::Corrupt,
        Error::Invalid(_, _) | Error::TooLong(_, _) => NativeSecretErrorKind::Denied,
        _ => NativeSecretErrorKind::Unavailable,
    };
    NativeSecretError::new(kind)
}

impl Service {
    fn encode(self, record: &NativeSecretRecord) -> Result<Vec<u8>, NativeSecretError> {
        if record.secret.is_empty() || record.secret.len() > MAX_NATIVE_SECRET_BYTES {
            return Err(NativeSecretError::new(NativeSecretErrorKind::Corrupt));
        }
        let length = u32::try_from(record.secret.len())
            .map_err(|_| NativeSecretError::new(NativeSecretErrorKind::Corrupt))?;
        let mut bytes = Vec::with_capacity(ENVELOPE_BYTES + record.secret.len());
        bytes.extend_from_slice(self.magic());
        bytes.extend_from_slice(&record.generation.as_bytes());
        bytes.extend_from_slice(&length.to_be_bytes());
        bytes.extend_from_slice(&record.secret);
        Ok(bytes)
    }

    fn decode(self, bytes: &[u8]) -> Result<NativeSecretRecord, NativeSecretError> {
        if bytes.len() < ENVELOPE_BYTES || !bytes.starts_with(self.magic()) {
            return Err(NativeSecretError::new(NativeSecretErrorKind::Corrupt));
        }
        let generation = NativeSecretGeneration::new(
            bytes[16..32]
                .try_into()
                .map_err(|_| NativeSecretError::new(NativeSecretErrorKind::Corrupt))?,
        )?;
        let length = usize::try_from(u32::from_be_bytes(
            bytes[32..36]
                .try_into()
                .map_err(|_| NativeSecretError::new(NativeSecretErrorKind::Corrupt))?,
        ))
        .map_err(|_| NativeSecretError::new(NativeSecretErrorKind::Corrupt))?;
        if length == 0 || length > MAX_NATIVE_SECRET_BYTES || bytes.len() != ENVELOPE_BYTES + length
        {
            return Err(NativeSecretError::new(NativeSecretErrorKind::Corrupt));
        }
        NativeSecretRecord::new(generation, bytes[ENVELOPE_BYTES..].to_vec())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        hash::{Hash, Hasher},
        sync::{Arc, Mutex},
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::*;

    #[derive(Clone, Default)]
    struct SyntheticBackend {
        service: Service,
        records: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    }

    impl SyntheticBackend {
        fn slot(&self, account: &NativeSecretAccount) -> String {
            format!("{}/{}", self.service.name(), account.as_str())
        }
    }

    impl Backend for SyntheticBackend {
        fn service(&self) -> Service {
            self.service
        }

        fn get(&self, account: &NativeSecretAccount) -> Result<Vec<u8>, NativeSecretError> {
            self.records
                .lock()
                .unwrap()
                .get(&self.slot(account))
                .cloned()
                .ok_or_else(|| NativeSecretError::new(NativeSecretErrorKind::NotFound))
        }

        fn set(
            &self,
            account: &NativeSecretAccount,
            _: Option<NativeSecretGeneration>,
            bytes: &[u8],
        ) -> Result<(), NativeSecretError> {
            self.records
                .lock()
                .unwrap()
                .insert(self.slot(account), bytes.to_vec());
            Ok(())
        }

        fn delete(
            &self,
            account: &NativeSecretAccount,
            _: NativeSecretGeneration,
        ) -> Result<(), NativeSecretError> {
            if self
                .records
                .lock()
                .unwrap()
                .remove(&self.slot(account))
                .is_some()
            {
                Ok(())
            } else {
                Err(NativeSecretError::new(NativeSecretErrorKind::NotFound))
            }
        }
    }

    fn generation(byte: u8) -> NativeSecretGeneration {
        NativeSecretGeneration::new([byte; 16]).unwrap()
    }

    fn record(generation: u8, value: &[u8]) -> NativeSecretRecord {
        NativeSecretRecord::new(self::generation(generation), value.to_vec()).unwrap()
    }

    fn unique_account(domain: u8) -> NativeSecretAccount {
        let seed = (
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            domain,
        );
        let mut digest = [0; 32];
        for chunk in 0..4_u8 {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            seed.hash(&mut hasher);
            chunk.hash(&mut hasher);
            digest[usize::from(chunk) * 8..usize::from(chunk + 1) * 8]
                .copy_from_slice(&hasher.finish().to_be_bytes());
        }
        NativeSecretAccount::from_digest(digest)
    }

    struct NativeCleanup {
        accounts: Vec<NativeSecretAccount>,
        foreign_service: String,
        foreign_account: NativeSecretAccount,
    }

    impl Drop for NativeCleanup {
        fn drop(&mut self) {
            let store = NativeSecretStore::new();
            for account in &self.accounts {
                if let Ok(record) = store.get(account) {
                    let _ = store.delete(account, record.generation());
                }
            }
            if let Ok(foreign) = native_entry(&self.foreign_service, self.foreign_account.as_str())
            {
                let _ = exclusive(|| foreign.delete_credential());
            }
        }
    }

    #[cfg(feature = "test-support")]
    #[test]
    fn gateway_credentials_are_disjoint_even_for_an_identical_account() {
        let production = Service::Gateway;
        assert_eq!(production.name(), "io.kuru.gateway");
        assert_eq!(production.magic(), b"KURU-CHAN-KEY-v1");
        let service = Service::FixtureGateway;
        assert_eq!(service.name(), "io.kuru.fixture.gateway");
        assert!(service.noninteractive() && production.noninteractive());
        assert!(Service::Subscription.noninteractive());
        assert!(!Service::Memory.noninteractive() && !Service::Mcp.noninteractive());
        let secret = record(41, b"synthetic gateway");
        let encoded = service.encode(&secret).unwrap();
        assert_eq!(service.decode(&encoded).unwrap(), secret);
        for other in [
            production,
            Service::Subscription,
            Service::Mcp,
            Service::Memory,
        ] {
            assert_ne!(service.name(), other.name());
            assert!(other.decode(&encoded).is_err());
            assert!(service.decode(&other.encode(&secret).unwrap()).is_err());
        }
        if !native_desktop_tests() {
            return;
        }
        // Opening the production service reads no item.
        let real = NativeSecretStore::gateway().unwrap();
        assert_eq!(real.store.backend.service().name(), production.name());
        assert!(!real.is_subscription());
        let gateway = NativeSecretStore::gateway_fixture().unwrap();
        assert_eq!(gateway.store.backend.service().name(), service.name());
        let subscription = NativeSecretStore::subscription_fixture().unwrap().unwrap();
        let account = unique_account(42);
        let other = record(42, b"synthetic subscription");
        let replacement = record(43, b"synthetic replacement");
        let missing = NativeSecretErrorKind::NotFound;
        let stale = NativeSecretErrorKind::Stale;
        for store in [&gateway, &subscription] {
            assert_eq!(store.get(&account).unwrap_err().kind(), missing);
        }
        // Finish cleanup before asserting the observed effects.
        subscription.create(&account, &other).unwrap();
        let installed = gateway.create(&account, &secret);
        let old = gateway.replace(&account, other.generation(), &replacement);
        let replaced = gateway.replace(&account, secret.generation(), &replacement);
        let refused = gateway.delete(&account, secret.generation());
        let received = NativeSecretStore::gateway_fixture().and_then(|store| store.get(&account));
        let removed = gateway.delete(&account, replacement.generation());
        let remaining = subscription.get(&account);
        let cleaned = subscription.delete(&account, other.generation());
        installed.unwrap();
        assert_eq!(old.unwrap_err().kind(), stale);
        replaced.unwrap();
        assert_eq!(refused.unwrap_err().kind(), stale);
        assert_eq!(received.unwrap(), replacement);
        removed.unwrap();
        assert_eq!(remaining.unwrap(), other);
        cleaned.unwrap();
        for store in [&gateway, &subscription] {
            assert_eq!(store.get(&account).unwrap_err().kind(), missing);
        }
    }

    #[cfg(feature = "test-support")]
    fn native_desktop_tests() -> bool {
        std::env::var_os("GITHUB_ACTIONS").as_deref() == Some(std::ffi::OsStr::new("true"))
            || std::env::var_os("KURU_TEST_NATIVE_SUBSCRIPTION").as_deref()
                == Some(std::ffi::OsStr::new("1"))
    }

    // This build has `test-support` enabled, as shipped builds do.
    #[cfg(feature = "test-support")]
    #[test]
    fn subscription_records_are_disjoint_and_only_the_fixture_service_is_tested() {
        let production = Service::Subscription;
        assert_eq!(production.name(), "io.kuru.chatgpt");
        assert_eq!(production.magic(), b"KURU-GPT-SECRET\0");
        let service = Service::FixtureSubscription;
        assert_eq!(service.name(), "io.kuru.fixture.chatgpt");
        let secret = record(17, b"synthetic subscription");
        let encoded = service.encode(&secret).unwrap();
        assert_eq!(service.decode(&encoded).unwrap(), secret);
        for other in [production, Service::Mcp, Service::Memory] {
            assert_ne!(other.name(), service.name());
            assert!(other.decode(&encoded).is_err());
            assert!(service.decode(&other.encode(&secret).unwrap()).is_err());
        }
        for (service, subscription) in [
            (production, true),
            (service, true),
            (Service::Mcp, false),
            (Service::Memory, false),
            (Service::FixtureMemory, false),
        ] {
            assert_eq!(service.is_subscription(), subscription);
            assert_eq!(service.noninteractive(), subscription);
        }
        if !native_desktop_tests() {
            return;
        }
        // Opening the production service reads no item.
        let real = NativeSecretStore::subscription().unwrap().unwrap();
        assert_eq!(real.store.backend.service().name(), production.name());
        assert!(real.is_subscription());
        let store = NativeSecretStore::subscription_fixture()
            .unwrap()
            .expect("native test service");
        assert_eq!(store.store.backend.service().name(), service.name());
        assert!(store.is_subscription());
        let account = unique_account(71);
        assert_eq!(
            store.get(&account).unwrap_err().kind(),
            NativeSecretErrorKind::NotFound
        );
        store.create(&account, &secret).unwrap();
        let observed = NativeSecretStore::subscription_fixture().and_then(|reopened| {
            reopened
                .ok_or_else(|| NativeSecretError::new(NativeSecretErrorKind::Unavailable))?
                .get(&account)
        });
        let rejected = store.delete(&account, generation(18));
        store.delete(&account, secret.generation()).unwrap();
        assert_eq!(observed.unwrap(), secret);
        assert_eq!(rejected.unwrap_err().kind(), NativeSecretErrorKind::Stale);
        assert_eq!(
            store.get(&account).unwrap_err().kind(),
            NativeSecretErrorKind::NotFound
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_subscription_discriminates_an_unavailable_session_and_an_access_refusal() {
        let no_session = keyring_core::Error::NoStorageAccess("unavailable session".into());
        let denied = keyring_core::Error::PlatformFailure("Windows error code 5".into());
        let other = keyring_core::Error::PlatformFailure("private data".into());
        assert_eq!(
            windows_noninteractive_error(no_session).kind(),
            NativeSecretErrorKind::Locked
        );
        assert_eq!(
            windows_noninteractive_error(denied).kind(),
            NativeSecretErrorKind::Denied
        );
        let error = windows_noninteractive_error(other);
        assert_eq!(error.kind(), NativeSecretErrorKind::Unavailable);
        assert!(!format!("{error:?} {error}").contains("private data"));
    }

    #[test]
    fn memory_and_mcp_use_distinct_services_and_reject_each_others_envelope() {
        // Only inspect the fixed bindings. Never ask the OS for this synthetic account.
        let mcp = NativeSecretStore::new().store.backend.service();
        let memory = NativeMemoryKeys.store().backend.service();
        assert_eq!(mcp.name(), "io.kuru.mcp.oauth");
        assert_eq!(memory.name(), "io.kuru.memory");
        let shared = SyntheticBackend::default();
        let tokens = Store::new(SyntheticBackend {
            service: mcp,
            ..shared.clone()
        });
        let keys = Store::new(SyntheticBackend {
            service: memory,
            ..shared
        });
        let account = NativeSecretAccount::from_digest([93; 32]);
        let token = record(4, b"token");
        let key = record(9, &[7; 32]);
        tokens.create(&account, &token).unwrap();
        keys.create(&account, &key).unwrap();
        assert_eq!(keys.get(&account).unwrap(), key);
        assert_eq!(tokens.get(&account).unwrap(), token);
        assert_eq!(
            keys.create(&account, &key).unwrap_err().kind(),
            NativeSecretErrorKind::Stale
        );

        let mcp_bytes = tokens.backend.get(&account).unwrap();
        let memory_bytes = keys.backend.get(&account).unwrap();
        #[cfg(feature = "test-support")]
        {
            let fixture = NativeSecretStore::memory_fixture().store.backend.service();
            assert_eq!(fixture.name(), "io.kuru.fixture.memory");
            for bytes in [&mcp_bytes, &memory_bytes] {
                assert_eq!(
                    fixture.decode(bytes).unwrap_err().kind(),
                    NativeSecretErrorKind::Corrupt
                );
            }
            let fixture_bytes = fixture.encode(&key).unwrap();
            for service in [memory, mcp] {
                assert_eq!(
                    service.decode(&fixture_bytes).unwrap_err().kind(),
                    NativeSecretErrorKind::Corrupt
                );
            }
        }
        let legacy = [
            b"KURU-MCP-SECRET\0".as_slice(),
            &[4; 16],
            &5u32.to_be_bytes(),
            b"token",
        ]
        .concat();
        assert_eq!(mcp_bytes, legacy);
        tokens.backend.set(&account, None, &memory_bytes).unwrap();
        keys.backend.set(&account, None, &mcp_bytes).unwrap();
        for store in [keys, tokens] {
            assert_eq!(
                store.get(&account).unwrap_err().kind(),
                NativeSecretErrorKind::Corrupt
            );
        }
    }

    #[test]
    fn exact_record_create_replace_delete_is_generation_checked_and_redacted() {
        let backend = SyntheticBackend::default();
        let store = Store::new(backend.clone());
        let account = NativeSecretAccount::from_digest([7; 32]);
        assert_eq!(
            store.get(&account).unwrap_err().kind(),
            NativeSecretErrorKind::NotFound
        );

        let first = record(1, b"recognizable-secret-one");
        store.create(&account, &first).unwrap();
        assert_eq!(store.get(&account).unwrap(), first);
        assert_eq!(
            store
                .create(&account, &record(2, b"loser"))
                .unwrap_err()
                .kind(),
            NativeSecretErrorKind::Stale
        );
        assert_eq!(
            store
                .replace(&account, generation(2), &record(3, b"loser"))
                .unwrap_err()
                .kind(),
            NativeSecretErrorKind::Stale
        );

        let second = record(2, b"recognizable-secret-two");
        store.replace(&account, generation(1), &second).unwrap();
        assert_eq!(store.get(&account).unwrap(), second);
        assert_eq!(
            store.delete(&account, generation(1)).unwrap_err().kind(),
            NativeSecretErrorKind::Stale
        );
        store.delete(&account, generation(2)).unwrap();
        assert_eq!(
            store.get(&account).unwrap_err().kind(),
            NativeSecretErrorKind::NotFound
        );

        let debug = format!("{first:?} {account:?} {:?}", generation(1));
        assert!(!debug.contains("recognizable-secret"));
        assert!(!debug.contains(&account.0));
    }

    #[test]
    fn record_codec_rejects_invalid_bounds_generation_and_shape() {
        assert!(NativeSecretAccount::new("not-a-digest".into()).is_err());
        assert!(NativeSecretGeneration::new([0; 16]).is_err());
        assert!(NativeSecretRecord::new(generation(1), Vec::new()).is_err());
        assert!(
            NativeSecretRecord::new(generation(1), vec![0; MAX_NATIVE_SECRET_BYTES + 1]).is_err()
        );
        assert_eq!(
            Service::Mcp
                .encode(&record(1, &vec![0; MAX_NATIVE_SECRET_BYTES]))
                .unwrap()
                .len(),
            MAX_NATIVE_ITEM_BYTES
        );
        assert_eq!(
            Service::Mcp.decode(b"malformed").unwrap_err().kind(),
            NativeSecretErrorKind::Corrupt
        );

        let mut encoded = Service::Mcp.encode(&record(1, b"value")).unwrap();
        encoded.push(0);
        assert_eq!(
            Service::Mcp.decode(&encoded).unwrap_err().kind(),
            NativeSecretErrorKind::Corrupt
        );
    }

    #[derive(Default)]
    struct FaultBackend {
        inner: SyntheticBackend,
        reads: Mutex<std::collections::VecDeque<Result<Vec<u8>, NativeSecretErrorKind>>>,
        write_error: Option<NativeSecretErrorKind>,
        delete_error: Option<NativeSecretErrorKind>,
        retain_deleted: bool,
    }

    impl Backend for FaultBackend {
        fn service(&self) -> Service {
            self.inner.service()
        }

        fn get(&self, account: &NativeSecretAccount) -> Result<Vec<u8>, NativeSecretError> {
            match self.reads.lock().unwrap().pop_front() {
                Some(value) => value.map_err(NativeSecretError::new),
                None => self.inner.get(account),
            }
        }

        fn set(
            &self,
            account: &NativeSecretAccount,
            previous: Option<NativeSecretGeneration>,
            bytes: &[u8],
        ) -> Result<(), NativeSecretError> {
            if let Some(kind) = self.write_error {
                return Err(NativeSecretError::new(kind));
            }
            self.inner.set(account, previous, bytes)
        }

        fn delete(
            &self,
            account: &NativeSecretAccount,
            previous: NativeSecretGeneration,
        ) -> Result<(), NativeSecretError> {
            if let Some(kind) = self.delete_error {
                return Err(NativeSecretError::new(kind));
            }
            if self.retain_deleted {
                Ok(())
            } else {
                self.inner.delete(account, previous)
            }
        }
    }

    #[test]
    fn uncertain_secret_backend_outcomes_never_claim_verified_write_or_deletion() {
        let account = NativeSecretAccount::from_digest([1; 32]);
        let adjacent = NativeSecretAccount::from_digest([2; 32]);
        let original = record(1, b"original-fake-secret");
        let replacement = record(2, b"replacement-fake-secret");
        let sentinel = record(3, b"adjacent-fake-secret");
        for kind in [
            NativeSecretErrorKind::Locked,
            NativeSecretErrorKind::Denied,
            NativeSecretErrorKind::Unavailable,
            NativeSecretErrorKind::Corrupt,
        ] {
            let backend = FaultBackend::default();
            backend
                .inner
                .set(&adjacent, None, &Service::Mcp.encode(&sentinel).unwrap())
                .unwrap();
            backend.reads.lock().unwrap().push_back(Err(kind));
            let store = Store::new(backend);
            let error = store.create(&account, &original).unwrap_err();
            assert_eq!(error.kind(), kind);
            assert!(!error.to_string().contains("fake-secret"));
            if kind == NativeSecretErrorKind::Locked {
                assert_eq!(error.to_string(), "native secret store is locked");
            }
            assert_eq!(store.get(&adjacent).unwrap(), sentinel);
            assert_eq!(
                store.get(&account).unwrap_err().kind(),
                NativeSecretErrorKind::NotFound
            );
        }
        let backend = FaultBackend {
            write_error: Some(NativeSecretErrorKind::Denied),
            ..Default::default()
        };
        backend
            .inner
            .set(&account, None, &Service::Mcp.encode(&original).unwrap())
            .unwrap();
        let store = Store::new(backend);
        assert_eq!(
            store
                .replace(&account, generation(1), &replacement)
                .unwrap_err()
                .kind(),
            NativeSecretErrorKind::Denied
        );
        assert_eq!(store.get(&account).unwrap(), original);
        // A native write returning success can still have an uncertain result.
        // Its readback must match the complete generation and secret envelope.
        let backend = FaultBackend::default();
        backend.reads.lock().unwrap().extend([
            Err(NativeSecretErrorKind::NotFound),
            Ok(Service::Mcp.encode(&replacement).unwrap()),
        ]);
        let store = Store::new(backend);
        assert_eq!(
            store.create(&account, &original).unwrap_err().kind(),
            NativeSecretErrorKind::Corrupt
        );
        assert_eq!(store.get(&account).unwrap(), original);
        for (retained, failure) in [
            (true, None),
            (false, Some(NativeSecretErrorKind::Unavailable)),
        ] {
            let backend = FaultBackend {
                retain_deleted: retained,
                ..Default::default()
            };
            backend
                .inner
                .set(&account, None, &Service::Mcp.encode(&original).unwrap())
                .unwrap();
            backend
                .inner
                .set(&adjacent, None, &Service::Mcp.encode(&sentinel).unwrap())
                .unwrap();
            if let Some(kind) = failure {
                backend
                    .reads
                    .lock()
                    .unwrap()
                    .extend([Ok(Service::Mcp.encode(&original).unwrap()), Err(kind)]);
            }
            let store = Store::new(backend);
            assert_eq!(
                store.delete(&account, generation(1)).unwrap_err().kind(),
                failure.unwrap_or(NativeSecretErrorKind::Stale)
            );
            assert_eq!(store.get(&adjacent).unwrap(), sentinel);
            if retained {
                assert_eq!(store.get(&account).unwrap(), original);
            }
        }
        let backend = FaultBackend {
            delete_error: Some(NativeSecretErrorKind::Denied),
            ..Default::default()
        };
        backend
            .inner
            .set(&account, None, &Service::Mcp.encode(&original).unwrap())
            .unwrap();
        let store = Store::new(backend);
        assert_eq!(
            store.delete(&account, generation(1)).unwrap_err().kind(),
            NativeSecretErrorKind::Denied
        );
        assert_eq!(store.get(&account).unwrap(), original);
    }

    #[test]
    fn a_changed_readback_during_replacement_cannot_authorize_a_stale_delete() {
        let account = NativeSecretAccount::from_digest([5; 32]);
        let original = record(1, b"old");
        let rotated = record(2, b"new");
        let divergent = record(2, b"different");
        let backend = FaultBackend::default();
        let encoded = Service::Mcp.encode(&original).unwrap();
        backend.inner.set(&account, None, &encoded).unwrap();
        backend
            .reads
            .lock()
            .unwrap()
            .extend([Ok(encoded), Ok(Service::Mcp.encode(&divergent).unwrap())]);
        let store = Store::new(backend);
        let error = store
            .replace(&account, original.generation(), &rotated)
            .unwrap_err();
        assert_eq!(error.kind(), NativeSecretErrorKind::Corrupt);
        assert_eq!(
            store
                .delete(&account, original.generation())
                .unwrap_err()
                .kind(),
            NativeSecretErrorKind::Stale
        );
        assert_eq!(store.get(&account).unwrap(), rotated);
    }

    #[test]
    fn native_secret_errors_are_typed_and_do_not_disclose_backend_payloads() {
        use keyring_core::Error;
        let cases = [
            (Error::NoEntry, NativeSecretErrorKind::NotFound),
            (
                Error::NoStorageAccess(Box::new(std::io::Error::other("fake-sensitive-data"))),
                NativeSecretErrorKind::Denied,
            ),
            (Error::NoDefaultStore, NativeSecretErrorKind::Unavailable),
            (
                Error::NotSupportedByStore("fake-sensitive-data".into()),
                NativeSecretErrorKind::Unavailable,
            ),
            (
                Error::BadEncoding(b"fake-sensitive-data".to_vec()),
                NativeSecretErrorKind::Corrupt,
            ),
            (
                Error::BadDataFormat(
                    b"fake-sensitive-data".to_vec(),
                    Box::new(std::io::Error::other("private account")),
                ),
                NativeSecretErrorKind::Corrupt,
            ),
            (
                Error::BadStoreFormat("fake-sensitive-data".into()),
                NativeSecretErrorKind::Corrupt,
            ),
            (Error::Ambiguous(Vec::new()), NativeSecretErrorKind::Corrupt),
            (
                Error::PlatformFailure(Box::new(std::io::Error::other("fake-sensitive-data"))),
                NativeSecretErrorKind::Unavailable,
            ),
            (
                Error::Invalid("fake-sensitive-data".into(), "private account".into()),
                NativeSecretErrorKind::Denied,
            ),
            (
                Error::TooLong("fake-sensitive-data".into(), 1),
                NativeSecretErrorKind::Denied,
            ),
        ];
        for (backend, kind) in cases {
            let error = map_keyring_error(backend);
            assert_eq!(error.kind(), kind);
            assert!(!format!("{error:?} {error}").contains("fake-sensitive-data"));
        }
    }

    #[test]
    fn native_store_reopens_replaces_deletes_and_isolates_adjacent_records() {
        let account = unique_account(1);
        let adjacent = unique_account(2);
        let foreign_service = format!("io.kuru.test.foreign.{}", std::process::id());
        let _cleanup = NativeCleanup {
            accounts: vec![account.clone(), adjacent.clone()],
            foreign_service: foreign_service.clone(),
            foreign_account: account.clone(),
        };
        let foreign = native_entry(&foreign_service, account.as_str()).unwrap();
        exclusive(|| foreign.set_secret(b"foreign-recognizable-secret"))
            .unwrap()
            .unwrap();

        let store = NativeSecretStore::new();
        assert_eq!(
            store.get(&account).unwrap_err().kind(),
            NativeSecretErrorKind::NotFound
        );
        let first = record(3, b"native-recognizable-secret-one");
        let other = record(4, b"native-recognizable-secret-adjacent");
        store.create(&account, &first).unwrap();
        store.create(&adjacent, &other).unwrap();
        assert_eq!(NativeSecretStore::default().get(&account).unwrap(), first);
        assert_eq!(
            store
                .create(&account, &record(5, b"stale"))
                .unwrap_err()
                .kind(),
            NativeSecretErrorKind::Stale
        );

        let second = record(5, b"native-recognizable-secret-two");
        store.replace(&account, generation(3), &second).unwrap();
        assert_eq!(store.get(&account).unwrap(), second);
        assert_eq!(store.get(&adjacent).unwrap(), other);
        assert_eq!(
            exclusive(|| foreign.get_secret()).unwrap().unwrap(),
            b"foreign-recognizable-secret"
        );

        store.delete(&account, generation(5)).unwrap();
        store.delete(&adjacent, generation(4)).unwrap();
        exclusive(|| foreign.delete_credential()).unwrap().unwrap();
        assert_eq!(
            store.get(&account).unwrap_err().kind(),
            NativeSecretErrorKind::NotFound
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_native_call_holds_the_shared_lock_until_it_finishes() {
        use crate::windows::credential_lock::CredentialLock;

        // The owning thread could take the lock again, so probe from others.
        let from_another_thread = |probe: fn() -> std::io::Result<CredentialLock>| {
            std::thread::spawn(move || probe().is_ok()).join().unwrap()
        };
        let free = exclusive(|| from_another_thread(CredentialLock::try_acquire)).unwrap();
        assert!(!free, "a native call did not hold the lock");
        assert!(from_another_thread(CredentialLock::acquire));
    }

    /// Leftover records accumulate until Credential Manager refuses every
    /// write for this user, so remove them even when an assertion fails.
    #[cfg(windows)]
    struct NativeRecords(Vec<NativeSecretAccount>);

    #[cfg(windows)]
    impl NativeRecords {
        fn new(count: u16) -> Self {
            let run = uuid::Uuid::new_v4();
            Self(
                (0..count)
                    .map(|index| {
                        let mut digest = [0; 32];
                        digest[..16].copy_from_slice(run.as_bytes());
                        digest[16..18].copy_from_slice(&index.to_be_bytes());
                        NativeSecretAccount::from_digest(digest)
                    })
                    .collect(),
            )
        }

        fn stored(&self) -> usize {
            let store = NativeSecretStore::new();
            self.0
                .iter()
                .filter(|account| store.get(account).is_ok())
                .count()
        }
    }

    #[cfg(windows)]
    impl Drop for NativeRecords {
        fn drop(&mut self) {
            let store = NativeSecretStore::new();
            for account in &self.0 {
                let current = store.get(account);
                let _ = current.and_then(|record| store.delete(account, record.generation()));
            }
        }
    }

    /// Each worker owns its records, as each alias lock holder does. Without
    /// the shared lock, every operation here can succeed and some deleted
    /// records still come back.
    #[cfg(windows)]
    #[test]
    fn concurrent_changes_to_different_native_records_all_take_effect() {
        const WORKERS: u16 = 10;
        const RECORDS_PER_WORKER: u16 = 40;

        fn change(account: &NativeSecretAccount) -> Result<(), (&'static str, NativeSecretError)> {
            let store = NativeSecretStore::new();
            let first = record(1, &[1; 1024]);
            let second = record(2, &[2; 1024]);
            store.create(account, &first).map_err(|e| ("create", e))?;
            store
                .replace(account, first.generation(), &second)
                .map_err(|e| ("replace", e))?;
            store
                .delete(account, second.generation())
                .map_err(|e| ("delete", e))
        }

        let records = NativeRecords::new(WORKERS * RECORDS_PER_WORKER);
        // A worker stops at its first failure, which keeps leftovers few.
        let failures: Vec<_> = std::thread::scope(|scope| {
            let workers: Vec<_> = records
                .0
                .chunks(usize::from(RECORDS_PER_WORKER))
                .map(|accounts| scope.spawn(move || accounts.iter().try_for_each(change)))
                .collect();
            workers
                .into_iter()
                .filter_map(|worker| worker.join().unwrap().err())
                .collect()
        });
        assert_eq!(
            (format!("{failures:?}"), records.stored()),
            ("[]".to_owned(), 0),
            "failed operations and records left after every worker finished"
        );
    }

    mod record_admission_contracts {
        use super::*;

        #[test]
        fn structured_diagnostics_and_error_sources_never_expose_secret_material() {
            let account = NativeSecretAccount::from_digest([11; 32]);
            let adjacent = NativeSecretAccount::from_digest([12; 32]);
            let payload = b"fake-diagnostic-secret\n{\"token\":\"private\"}";
            let original = record(13, payload);
            let sentinel = record(14, b"fake-adjacent-diagnostic-record");
            let backend = FaultBackend::default();
            backend
                .inner
                .set(&account, None, &Service::Mcp.encode(&original).unwrap())
                .unwrap();
            backend
                .inner
                .set(&adjacent, None, &Service::Mcp.encode(&sentinel).unwrap())
                .unwrap();
            let store = Store::new(backend);
            let diagnostic = format!("{:#?}", store.get(&account).unwrap());
            assert_eq!(store.get(&account).unwrap().secret(), payload);
            assert!(diagnostic.contains("[redacted]"));
            assert!(diagnostic.contains("[opaque]"));
            assert!(!diagnostic.contains("fake-diagnostic-secret"));
            assert!(!diagnostic.contains(account.as_str()));
            for kind in [
                NativeSecretErrorKind::NotFound,
                NativeSecretErrorKind::Stale,
                NativeSecretErrorKind::Denied,
                NativeSecretErrorKind::Unavailable,
                NativeSecretErrorKind::Corrupt,
            ] {
                store.backend.reads.lock().unwrap().push_back(Err(kind));
                let error = store.get(&account).unwrap_err();
                assert_eq!(error.kind(), kind);
                assert!(std::error::Error::source(&error).is_none());
                let diagnostic = format!("{error} {error:#?}");
                assert!(!diagnostic.contains("fake-diagnostic-secret"));
                assert!(!diagnostic.contains(account.as_str()));
                assert_eq!(store.get(&account).unwrap(), original);
                assert_eq!(store.get(&adjacent).unwrap(), sentinel);
            }
            assert_eq!(store.backend.inner.records.lock().unwrap().len(), 2);
        }

        #[test]
        fn literal_accounts_admit_only_exact_lowercase_digest_bytes() {
            let backend = SyntheticBackend::default();
            let store = Store::new(backend.clone());
            let literal = "a".repeat(ACCOUNT_HEX_BYTES);
            let admitted = NativeSecretAccount::new(literal.clone()).unwrap();
            assert_eq!(admitted.as_str(), literal);
            let original = record(1, b"fake-account-sentinel");
            store.create(&admitted, &original).unwrap();
            for invalid in [
                "A".repeat(ACCOUNT_HEX_BYTES),
                "g".repeat(ACCOUNT_HEX_BYTES),
                "\0".repeat(ACCOUNT_HEX_BYTES),
                "é".repeat(ACCOUNT_HEX_BYTES / 2),
            ] {
                assert_eq!(invalid.len(), ACCOUNT_HEX_BYTES);
                let error = NativeSecretAccount::new(invalid).unwrap_err();
                assert_eq!(error.kind(), NativeSecretErrorKind::Corrupt);
                assert_eq!(store.get(&admitted).unwrap(), original);
                assert_eq!(backend.records.lock().unwrap().len(), 1);
            }
            store.delete(&admitted, original.generation()).unwrap();
            assert!(backend.records.lock().unwrap().is_empty());
        }

        #[test]
        fn corrupt_native_envelopes_remain_intact_across_every_mutating_admission() {
            let account = NativeSecretAccount::from_digest([1; 32]);
            let adjacent = NativeSecretAccount::from_digest([2; 32]);
            let original = record(3, b"recognizable-fake-envelope-payload");
            let replacement = record(4, b"fake-replacement");
            let sentinel = record(5, b"fake-adjacent-record");
            let encoded = Service::Mcp.encode(&original).unwrap();
            for fault in 0..7 {
                let mut corrupt = encoded.clone();
                match fault {
                    0 => corrupt[0] ^= 0x80,
                    1 => {
                        corrupt[Service::Mcp.magic().len()..Service::Mcp.magic().len() + 16].fill(0)
                    }
                    2 => corrupt[Service::Mcp.magic().len() + 16..ENVELOPE_BYTES].fill(0),
                    3 => corrupt[Service::Mcp.magic().len() + 16..ENVELOPE_BYTES]
                        .copy_from_slice(&((MAX_NATIVE_SECRET_BYTES + 1) as u32).to_be_bytes()),
                    4 => {
                        corrupt.pop();
                    }
                    5 => corrupt.push(0),
                    _ => corrupt.truncate(ENVELOPE_BYTES - 1),
                }
                let backend = SyntheticBackend::default();
                backend.set(&account, None, &corrupt).unwrap();
                let store = Store::new(backend.clone());
                store.create(&adjacent, &sentinel).unwrap();
                for error in [
                    store.get(&account).unwrap_err(),
                    store
                        .replace(&account, original.generation(), &replacement)
                        .unwrap_err(),
                    store.delete(&account, original.generation()).unwrap_err(),
                ] {
                    assert_eq!(
                        error.kind(),
                        NativeSecretErrorKind::Corrupt,
                        "fault {fault}"
                    );
                    let diagnostic = format!("{error} {error:?}");
                    assert!(!diagnostic.contains("recognizable-fake-envelope-payload"));
                    assert!(!diagnostic.contains(account.as_str()));
                }
                assert_eq!(
                    store.create(&account, &replacement).unwrap_err().kind(),
                    NativeSecretErrorKind::Stale,
                );
                assert_eq!(backend.get(&account).unwrap(), corrupt);
                assert_eq!(store.get(&adjacent).unwrap(), sentinel);
                assert_eq!(backend.records.lock().unwrap().len(), 2);
            }
        }

        #[test]
        fn accepted_writes_with_failed_readback_preserve_uncertain_effects() {
            let account = NativeSecretAccount::from_digest([1; 32]);
            let adjacent = NativeSecretAccount::from_digest([2; 32]);
            let original = record(1, b"fake-accepted-create");
            let replacement = record(2, b"fake-accepted-replacement");
            let sentinel = record(3, b"fake-adjacent-sentinel");
            for kind in [
                NativeSecretErrorKind::Denied,
                NativeSecretErrorKind::Unavailable,
            ] {
                let backend = FaultBackend::default();
                backend
                    .inner
                    .set(&adjacent, None, &Service::Mcp.encode(&sentinel).unwrap())
                    .unwrap();
                backend
                    .reads
                    .lock()
                    .unwrap()
                    .extend([Err(NativeSecretErrorKind::NotFound), Err(kind)]);
                let store = Store::new(backend);
                assert_eq!(store.create(&account, &original).unwrap_err().kind(), kind);
                assert_eq!(store.get(&account).unwrap(), original);
                store
                    .backend
                    .reads
                    .lock()
                    .unwrap()
                    .extend([Ok(Service::Mcp.encode(&original).unwrap()), Err(kind)]);
                assert_eq!(
                    store
                        .replace(&account, original.generation(), &replacement)
                        .unwrap_err()
                        .kind(),
                    kind,
                );
                assert_eq!(store.get(&account).unwrap(), replacement);
                assert_eq!(store.get(&adjacent).unwrap(), sentinel);
                assert_eq!(store.backend.inner.records.lock().unwrap().len(), 2);
            }
        }
    }
}
