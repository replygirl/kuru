//! Only the owner holds a live unwrapped key. Every branch of that store
//! shares it. The native image and the live identity carry only Descriptor.
use std::{
    borrow::Cow,
    fmt::{self, Write},
    sync::{Arc, OnceLock},
};

use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::AeadInOut};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::Zeroizing;

use super::{
    DirectoryKey, KeyId, KeyRefusal,
    history::{Aliases, History},
};

const NONCE: usize = 24;
const TAG: usize = 16;
const KEY_BYTES: usize = 64;
const VERSION: u8 = 1;

fn wire_bytes(logical: usize) -> usize {
    logical
        .saturating_add(NONCE + TAG)
        .saturating_mul(4)
        .div_ceil(3)
}

/// Do not include secret or wrapped bytes in ordinary projections. Only
/// explicit serialization of the private identity and backup manifest needs
/// the authenticated envelope.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Descriptor {
    version: u8,
    pub(super) directory: KeyId,
    wrapped: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) history: Option<History>,
}

impl fmt::Debug for Descriptor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Descriptor([wrapped])")
    }
}

#[derive(Clone, Default)]
pub(crate) struct Values(Option<Arc<Active>>, Option<Arc<OnceLock<Aliases>>>);

struct Active {
    binding: Vec<u8>,
    descriptor: Descriptor,
    cipher: XChaCha20Poly1305,
    receipts: Zeroizing<[u8; 32]>,
}

impl fmt::Debug for Values {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Values")
            .field("sealed", &self.sealed())
            .finish()
    }
}

/// Bind each text field to its stable address. Message sequences stay
/// immutable through an authorized layout move or transfer of custody.
#[derive(Clone, Copy)]
pub(crate) enum Cell<'a> {
    Message(i64),
    Origin(i64),
    Derived(i64),
    Continuation(i64),
    State(&'a [u8]),
    Summary(&'a str),
    Label(&'a str),
    Legacy(&'a str),
    Fork(&'a str),
    Workspace(&'a str),
    User(&'a str),
    Terminal(&'a str),
    Attribution(&'a str),
}

impl Cell<'_> {
    fn address(self) -> Vec<u8> {
        let sequence;
        let (field, key): (u8, &[u8]) = match self {
            Self::Message(id) | Self::Origin(id) | Self::Derived(id) | Self::Continuation(id) => {
                sequence = id.to_be_bytes();
                let tag = match self {
                    Self::Message(_) => 1,
                    Self::Origin(_) => 2,
                    Self::Continuation(_) => 13,
                    _ => 3,
                };
                (tag, &sequence)
            }
            Self::State(key) => (4, key),
            Self::Summary(id) => (5, id.as_bytes()),
            Self::Label(id) => (6, id.as_bytes()),
            Self::Legacy(id) => (7, id.as_bytes()),
            Self::Fork(id) => (8, id.as_bytes()),
            Self::Workspace(id) => (9, id.as_bytes()),
            Self::User(id) => (10, id.as_bytes()),
            Self::Terminal(id) => (11, id.as_bytes()),
            Self::Attribution(id) => (12, id.as_bytes()),
        };
        [&[VERSION, field][..], key].concat()
    }
}

fn cipher(key: &[u8]) -> Result<XChaCha20Poly1305> {
    XChaCha20Poly1305::new_from_slice(key).map_err(|_| KeyRefusal::Wrong.into())
}

fn seal(cipher: &XChaCha20Poly1305, aad: &[u8], msg: &[u8]) -> Result<String> {
    let mut nonce = XNonce::default();
    getrandom::fill(&mut nonce).map_err(|_| KeyRefusal::Unavailable)?;
    let mut frame = Vec::with_capacity(msg.len() + NONCE + TAG);
    frame.extend_from_slice(msg);
    cipher
        .encrypt_in_place(&nonce, aad, &mut frame)
        .map_err(|_| anyhow::anyhow!("could not protect a memory value"))?;
    frame.extend_from_slice(&nonce);
    Ok(URL_SAFE_NO_PAD.encode(frame))
}

fn open(cipher: &XChaCha20Poly1305, aad: &[u8], text: &str) -> Option<Vec<u8>> {
    let mut frame = URL_SAFE_NO_PAD.decode(text).ok()?;
    let end = frame.len().checked_sub(NONCE)?;
    let nonce = XNonce::try_from(&frame[end..]).ok()?;
    frame.truncate(end);
    cipher.decrypt_in_place(&nonce, aad, &mut frame).ok()?;
    Some(frame)
}

fn binding(instance: &str, scope: &str) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&(
        "kuru.memory.store",
        VERSION,
        instance,
        scope,
    ))?)
}

impl Descriptor {
    fn binding(&self, instance: &str, scope: &str) -> Result<Vec<u8>> {
        let mut aad = binding(instance, scope)?;
        if let Some(history) = &self.history {
            aad.extend(serde_json::to_vec(history)?);
        }
        Ok(aad)
    }

    pub(crate) fn link(
        &self,
        key: &DirectoryKey,
        sql: (&str, &str),
        record: History,
    ) -> Result<Self> {
        record.check()?;
        ensure!(
            self.history.is_none() && self.directory == key.id(),
            KeyRefusal::Changed
        );
        let cipher = cipher(key.0.as_slice())?;
        let bytes = Zeroizing::new(
            open(&cipher, &self.binding(sql.0, sql.1)?, &self.wrapped)
                .context(KeyRefusal::Wrong)?,
        );
        let mut next = self.clone();
        next.history = Some(record);
        next.wrapped = seal(&cipher, &next.binding(sql.0, sql.1)?, &bytes)?;
        Ok(next)
    }

    pub(crate) fn check(&self) -> Result<()> {
        ensure!(
            self.version == VERSION && self.wrapped.len() == wire_bytes(KEY_BYTES),
            KeyRefusal::Changed
        );
        if let Some(link) = &self.history {
            link.check()?;
        }
        Ok(())
    }

    pub(super) fn unlock(&self, key: &DirectoryKey, instance: &str, scope: &str) -> Result<Values> {
        self.check()?;
        ensure!(self.directory == key.id(), KeyRefusal::Wrong);
        let address = self.binding(instance, scope)?;
        let bytes = Zeroizing::new(
            open(&cipher(key.0.as_slice())?, &address, &self.wrapped).context(KeyRefusal::Wrong)?,
        );
        let material: &[u8; KEY_BYTES] =
            bytes.as_slice().try_into().map_err(|_| KeyRefusal::Wrong)?;
        Values::active(self.clone(), material, address)
    }
}

impl Values {
    pub(super) fn create(key: &DirectoryKey, instance: &str, scope: &str) -> Result<Self> {
        let mut bytes = Zeroizing::new([0; KEY_BYTES]);
        getrandom::fill(bytes.as_mut_slice()).map_err(|_| KeyRefusal::Unavailable)?;
        let address = binding(instance, scope)?;
        let descriptor = Descriptor {
            version: VERSION,
            history: None,
            directory: key.id(),
            wrapped: seal(&cipher(key.0.as_slice())?, &address, bytes.as_slice())?,
        };
        Self::active(descriptor, &bytes, address)
    }

    fn active(descriptor: Descriptor, bytes: &[u8; KEY_BYTES], binding: Vec<u8>) -> Result<Self> {
        let mut receipts = Zeroizing::new([0; 32]);
        receipts.copy_from_slice(&bytes[32..]);
        let aliases = descriptor
            .history
            .as_ref()
            .map(|_| Arc::new(OnceLock::new()));
        Ok(Self(
            Some(Arc::new(Active {
                descriptor,
                binding,
                cipher: cipher(&bytes[..32])?,
                receipts,
            })),
            aliases,
        ))
    }

    pub(super) fn admits(
        &self,
        descriptor: &Descriptor,
        instance: &str,
        scope: &str,
    ) -> Result<()> {
        let selected = self.0.as_ref().context(KeyRefusal::Changed)?;
        ensure!(
            selected.descriptor == *descriptor
                && selected.binding == descriptor.binding(instance, scope)?,
            KeyRefusal::Changed
        );
        Ok(())
    }

    pub(crate) fn descriptor(&self) -> Option<&Descriptor> {
        self.0.as_ref().map(|active| &active.descriptor)
    }

    pub(crate) fn sealed(&self) -> bool {
        self.0.is_some()
    }

    pub(super) fn for_image(&self) -> Self {
        Self(
            self.0.clone(),
            self.1.as_ref().map(|_| Arc::new(OnceLock::new())),
        )
    }

    pub(crate) async fn load_revisions(&self, pool: &crate::pool::MemoryPool) -> Result<()> {
        if let Some(aliases) = &self.1
            && aliases.get().is_none()
        {
            let history = self
                .descriptor()
                .and_then(|d| d.history.as_ref())
                .context(KeyRefusal::Changed)?;
            let checked =
                crate::pool::within(crate::store::QUERY_TIMEOUT, history.load(pool)).await??;
            aliases.set(checked).map_err(|_| KeyRefusal::Changed)?;
        }
        Ok(())
    }

    pub(crate) fn physical<'a>(&'a self, revision: &'a str) -> &'a str {
        self.1
            .as_ref()
            .and_then(|a| a.get())
            .and_then(|a| a.physical(revision))
            .unwrap_or(revision)
    }
    pub(crate) fn logical<'a>(&'a self, revision: &'a str) -> &'a str {
        self.1
            .as_ref()
            .and_then(|a| a.get())
            .and_then(|a| a.logical(revision))
            .unwrap_or(revision)
    }

    /// SQL prefilters may bound on physical length. Every decoded value
    /// still passes the existing logical and per-request budgets.
    pub(crate) fn stored_len(&self, logical: usize) -> usize {
        if self.sealed() {
            wire_bytes(logical)
        } else {
            logical
        }
    }

    pub(crate) fn write<'a>(&self, field: Cell<'_>, text: &'a str) -> Result<Cow<'a, str>> {
        match &self.0 {
            None => Ok(Cow::Borrowed(text)),
            Some(active) => Ok(Cow::Owned(seal(
                &active.cipher,
                &field.address(),
                text.as_bytes(),
            )?)),
        }
    }

    pub(crate) fn read(&self, field: Cell<'_>, value: String) -> Result<String> {
        let Some(active) = &self.0 else {
            return Ok(value);
        };
        let bytes = open(&active.cipher, &field.address(), &value)
            .context("sealed memory record failed authentication")?;
        String::from_utf8(bytes).map_err(|_| anyhow::anyhow!("invalid sealed memory text"))
    }

    pub(crate) fn write_owned(&self, field: Cell<'_>, text: String) -> Result<String> {
        if self.sealed() {
            Ok(self.write(field, &text)?.into_owned())
        } else {
            Ok(text)
        }
    }

    pub(crate) fn write_json<T: Serialize>(
        &self,
        field: Cell<'_>,
        value: Option<&T>,
    ) -> Result<Option<String>> {
        value
            .map(|item| self.write_owned(field, serde_json::to_string(item)?))
            .transpose()
    }

    pub(crate) fn optional(
        &self,
        field: Cell<'_>,
        value: Option<String>,
    ) -> Result<Option<String>> {
        value.map(|text| self.read(field, text)).transpose()
    }

    /// Only equality is observable for a request witness. Keep the fixed
    /// receipt width and hide even repeated requests across operation IDs.
    pub(crate) fn receipt<'a>(&self, operation: &str, digest: &'a str) -> Result<Cow<'a, str>> {
        let Some(active) = &self.0 else {
            return Ok(Cow::Borrowed(digest));
        };
        let mut mac = Hmac::<Sha256>::new_from_slice(active.receipts.as_slice())
            .map_err(|_| KeyRefusal::Wrong)?;
        mac.update(operation.as_bytes());
        mac.update(digest.as_bytes());
        let mut witness = String::with_capacity(64);
        for byte in mac.finalize().into_bytes() {
            write!(witness, "{byte:02x}")?;
        }
        Ok(Cow::Owned(witness))
    }
}
