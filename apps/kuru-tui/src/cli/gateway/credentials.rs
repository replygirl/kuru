//! Only the native service retains bot credentials. An exclusive service
//! guard prevents the running receiver from outliving a local replacement.
use super::{Channel, Receiver, Store};
use anyhow::{Context, Result, ensure};
use kuru_gateway::credentials_valid;
use kuru_platform::secret::{
    MAX_NATIVE_SECRET_BYTES, NativeSecretAccount, NativeSecretErrorKind, NativeSecretGeneration,
    NativeSecretRecord, NativeSecretStore,
};
use sha2::{Digest, Sha256};
use std::io::{IsTerminal, Read};
use uuid::Uuid;
use zeroize::Zeroizing;

fn native_store() -> Result<NativeSecretStore> {
    #[cfg(test)]
    let store = NativeSecretStore::gateway_fixture()?;
    #[cfg(not(test))]
    let store = NativeSecretStore::gateway()?;
    Ok(store)
}

fn account(store: &Store, channel: Channel, create: bool) -> Result<NativeSecretAccount> {
    let (root, nonce) = store.namespace(create)?;
    Ok(NativeSecretAccount::from_digest(
        Sha256::new()
            .chain_update(b"kuru/messaging/credentials/v1\0")
            .chain_update(root)
            .chain_update(nonce.as_bytes())
            .chain_update(channel.name().as_bytes())
            .finalize()
            .into(),
    ))
}

fn existing(
    native: &NativeSecretStore,
    account: &NativeSecretAccount,
) -> Result<Option<NativeSecretRecord>> {
    match native.get(account) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == NativeSecretErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub(super) fn add(store: &Store, channel: Channel) -> Result<()> {
    let input = std::io::stdin();
    ensure!(
        !input.is_terminal(),
        "pipe the credentials from a secret manager to avoid echoing them"
    );
    install(store, channel, input.lock())
}

fn read(channel: Channel, input: impl Read) -> Result<Zeroizing<Vec<u8>>> {
    // One slot past the bound detects an oversized pipe without leaving
    // earlier credential fragments in discarded allocations.
    let mut bytes = Zeroizing::new(Vec::with_capacity(MAX_NATIVE_SECRET_BYTES + 1));
    input
        .take(MAX_NATIVE_SECRET_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| anyhow::anyhow!("could not read gateway credentials"))?;
    ensure!(
        bytes.len() <= MAX_NATIVE_SECRET_BYTES && credentials_valid(channel, &bytes),
        "invalid {} credentials on standard input",
        channel.operator()
    );
    Ok(bytes)
}

/// Check both identity locks before and after the native lookup.
pub(super) fn installed(
    receiver: &Receiver,
    channel: Channel,
) -> Result<Option<Zeroizing<Vec<u8>>>> {
    receiver.check()?;
    let key = account(&receiver.store, channel, false)?;
    let native = native_store()?;
    let record = existing(&native, &key)?;
    receiver.check()?;
    ensure!(
        account(&receiver.store, channel, false)? == key,
        "gateway credential namespace changed"
    );
    let Some(record) = record else {
        return Ok(None);
    };
    ensure!(
        credentials_valid(channel, record.secret()),
        "invalid saved gateway credentials"
    );
    Ok(Some(Zeroizing::new(record.secret().to_vec())))
}

/// An interrupted pipe must not keep the Tokio runtime alive.
pub(super) async fn piped(channel: Channel) -> Result<Zeroizing<Vec<u8>>> {
    ensure!(
        !std::io::stdin().is_terminal(),
        "pipe the credentials from a secret manager to avoid echoing them"
    );
    let (send, recv) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("kuru-gateway-input".into())
        .spawn(move || {
            let _ = send.send(read(channel, std::io::stdin().lock()));
        })
        .context("start bounded gateway input")?;
    recv.await.context("gateway input stopped")?
}

fn install(store: &Store, channel: Channel, input: impl Read) -> Result<()> {
    let mut bytes = read(channel, input)?;
    let record = NativeSecretRecord::new(
        NativeSecretGeneration::new(*Uuid::new_v4().as_bytes())?,
        std::mem::take(&mut bytes),
    )?;
    let _guard = store.service()?;
    let native = native_store()?;
    let key = account(store, channel, true)?;
    match existing(&native, &key)? {
        None => native.create(&key, &record)?,
        Some(previous) => native.replace(&key, previous.generation(), &record)?,
    }
    Ok(())
}

pub(super) fn remove(store: &Store, channel: Channel) -> Result<()> {
    let _guard = store.service()?;
    let key = account(store, channel, false)?;
    let native = native_store()?;
    let previous =
        existing(&native, &key)?.context("no credentials configured for this channel")?;
    native.delete(&key, previous.generation())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_input_and_disjoint_names_are_checked_before_service_use() -> Result<()> {
        let first = tempfile::tempdir()?;
        let second = tempfile::tempdir()?;
        let a = super::super::tests::area(first.path())?;
        let b = super::super::tests::area(second.path())?;
        assert!(a.namespace(false).is_err());
        for value in [
            vec![],
            b"17:SECRET\nOTHER\n".to_vec(),
            vec![b'x'; MAX_NATIVE_SECRET_BYTES + 1],
        ] {
            let issue = install(&a, Channel::Telegram, value.as_slice()).unwrap_err();
            assert!(!format!("{issue:?}").contains("SECRET"));
        }
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("SECRET inside pipe error"))
            }
        }
        let issue = install(&a, Channel::Telegram, Broken).unwrap_err();
        assert!(
            issue
                .to_string()
                .contains("could not read gateway credentials")
        );
        assert!(!format!("{issue:?}").contains("SECRET"));
        assert!(a.namespace(false).is_err());
        let one = account(&a, Channel::Telegram, true)?;
        assert_eq!(one, account(&a, Channel::Telegram, false)?);
        assert_ne!(one, account(&b, Channel::Telegram, true)?);
        assert_ne!(one, account(&a, Channel::Slack, false)?);

        Ok(())
    }

    #[cfg(feature = "test-support")]
    #[test]
    fn native_gateway_rotation_uses_a_distinct_synthetic_account() -> Result<()> {
        if std::env::var_os("GITHUB_ACTIONS").as_deref() != Some(std::ffi::OsStr::new("true"))
            && std::env::var_os("KURU_TEST_NATIVE_SUBSCRIPTION").as_deref()
                != Some(std::ffi::OsStr::new("1"))
        {
            return Ok(());
        }
        let directory = tempfile::tempdir()?;
        let store = super::super::tests::area(directory.path())?;
        let channel = Channel::Telegram;
        let native = native_store()?;
        let key = account(&store, channel, true)?;
        assert!(existing(&native, &key)?.is_none());
        let initial = &b"17:synthetic_A\n"[..];
        let second = &b"17:synthetic_B\n"[..];
        let proof = (|| -> Result<()> {
            let running = store.service()?;
            ensure!(install(&store, channel, initial).is_err());
            ensure!(remove(&store, channel).is_err());
            drop(running);
            ensure!(existing(&native, &key)?.is_none());
            install(&store, channel, initial)?;
            let before = existing(&native, &key)?.context("missing synthetic credential")?;
            install(&store, channel, second)?;
            let current = existing(&native, &key)?.context("missing rotated credential")?;
            ensure!(before.secret() == initial && current.secret() == second);
            ensure!(before.generation() != current.generation());
            let active = Receiver::open(super::super::tests::area(directory.path())?)?;
            ensure!(
                installed(&active, channel)?
                    .context("missing test account")?
                    .as_slice()
                    == second
            );
            ensure!(installed(&active, Channel::Discord)?.is_none());
            ensure!(install(&store, channel, initial).is_err());
            drop(active);
            ensure!(existing(&native, &account(&store, Channel::Slack, false)?)?.is_none());
            remove(&store, channel)?;
            ensure!(existing(&native, &key)?.is_none());
            ensure!(remove(&store, channel).is_err());
            Ok(())
        })();
        // Always retire our unique fixture record on an intermediate error.
        if let Some(leftover) = existing(&native, &key)? {
            native.delete(&key, leftover.generation())?;
        }
        ensure!(existing(&native, &key)?.is_none());
        proof
    }
}
