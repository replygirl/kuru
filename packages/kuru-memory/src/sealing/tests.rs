use super::*;
use crate as kuru_memory;
use crate::test_support;
use std::{fs, path::Path, sync::Mutex};

#[derive(Default)]
struct Synthetic {
    item: Option<(NativeSecretAccount, NativeSecretRecord)>,
    fail_read: Option<NativeSecretErrorKind>,
    fail_install: Option<NativeSecretErrorKind>,
    calls: usize,
    installs: usize,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<Synthetic>>);

impl Keys for Fake {
    fn read(&self, account: &NativeSecretAccount) -> Result<NativeSecretRecord> {
        let mut inner = self.0.lock().unwrap();
        inner.calls += 1;
        if let Some(error) = inner.fail_read {
            return Err(error.into());
        }
        inner
            .item
            .as_ref()
            .filter(|(stored, _)| stored == account)
            .map(|(_, record)| record.clone())
            .ok_or(KeyRefusal::Missing)
    }

    fn install(&self, account: &NativeSecretAccount, record: &NativeSecretRecord) -> Result<()> {
        let mut inner = self.0.lock().unwrap();
        inner.calls += 1;
        if let Some(error) = inner.fail_install {
            return Err(error.into());
        }
        if inner.item.is_some() {
            return Err(KeyRefusal::Changed);
        }
        inner.installs += 1;
        inner.item = Some((account.clone(), record.clone()));
        Ok(())
    }
}

fn retained(path: &Path) -> anyhow::Result<Arc<Directory>> {
    Ok(Arc::new(files::directory(path)?))
}

fn accepted() -> Option<Present> {
    Some(Box::new(|_, _| true))
}

fn unexpected() -> Option<Present> {
    Some(Box::new(|_, _| {
        panic!("a recovery key was unexpectedly offered")
    }))
}

#[tokio::test]
async fn new_project_policy_prepares_only_the_confirmed_directory_key() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let keys = Fake::default();
        let mut options = store::OpenOptions::new(
            root.path().to_owned(),
            format!("project/{}", "1".repeat(64)),
        );
        options.sealing.provider = Some(Arc::new(keys.clone()));
        options.request_sealed_creation(accepted()).await?;
        let first = options.sealing.for_creation(root.path()).await?.unwrap();
        options.project_scope = format!("project/{}", "2".repeat(64));
        options.request_sealed_creation(unexpected()).await?;
        let second = options.sealing.for_creation(root.path()).await?.unwrap();
        assert!(first.id() == second.id());
        assert_eq!(keys.0.lock().unwrap().installs, 1);
        assert!(!root.path().join("memory").try_exists()?);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn first_use_serializes_confirmation_and_reuses_the_same_directory_key() -> anyhow::Result<()>
{
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let data = retained(root.path())?;
        let keys = Fake::default();
        assert_eq!(
            for_new_seal(data.clone(), keys.clone(), None)
                .await
                .unwrap_err(),
            KeyRefusal::Unconfirmed
        );
        assert_eq!(keys.0.lock().unwrap().calls, 0);
        assert_eq!(fs::read_dir(root.path())?.count(), 0);

        let seen = Arc::new(Mutex::new(Vec::new()));
        let receiver = || -> Option<Present> {
            let seen = seen.clone();
            let owner = data.clone();
            let keys = keys.clone();
            Some(Box::new(move |warning, key| {
                assert!(warning.contains("both this key and the keychain"));
                assert!(keys.0.lock().unwrap().item.is_some());
                let pending = Retained::inspect(&owner).unwrap().unwrap();
                assert!(!pending.marker.confirmed);
                assert!(
                    pending
                        .marker
                        .id
                        .resolve(&keys, Some(Zeroizing::new(key.to_owned())))
                        .is_ok()
                );
                seen.lock().unwrap().push(Zeroizing::new(key.to_owned()));
                true
            }))
        };
        let (left, right) = tokio::join!(
            for_new_seal(data.clone(), keys.clone(), receiver()),
            for_new_seal(retained(root.path())?, keys.clone(), receiver()),
        );
        let left = left?;
        assert!(left.0 == right?.0);
        assert_eq!(keys.0.lock().unwrap().installs, 1);
        assert!(Retained::inspect(&data)?.unwrap().marker.confirmed);
        assert!(left.0 == for_new_seal(data.clone(), keys.clone(), None).await?.0);
        assert!(
            left.0
                == for_new_seal(data.clone(), keys.clone(), unexpected())
                    .await?
                    .0
        );

        let issued = seen.lock().unwrap();
        assert_eq!(issued.len(), 1);
        assert!(issued[0] == left.recovery());
        let marker = fs::read(root.path().join(ROOT).join(RECORD))?;
        assert!(
            !marker
                .windows(left.0.len())
                .any(|window| window == left.0.as_slice())
        );
        assert!(!String::from_utf8(marker)?.contains(&issued[0][PREFIX.len()..]));
        assert_eq!(format!("{left:?}"), "DirectoryKey([redacted])");
        assert!(!root.path().join("memory").exists());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn interrupted_presentation_only_resumes_the_pending_key() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let data = retained(root.path())?;
        let keys = Fake::default();
        let offered = Arc::new(Mutex::new(None));
        let first = offered.clone();
        let interrupted: Present = Box::new(move |_, key| {
            *first.lock().unwrap() = Some(Zeroizing::new(key.to_owned()));
            false
        });
        assert_eq!(
            for_new_seal(data.clone(), keys.clone(), Some(interrupted))
                .await
                .unwrap_err(),
            KeyRefusal::Unconfirmed
        );
        assert_eq!(
            for_new_seal(data.clone(), keys.clone(), None)
                .await
                .unwrap_err(),
            KeyRefusal::Unconfirmed
        );
        let pending = Retained::inspect(&data)?.unwrap();
        assert!(!pending.marker.confirmed);
        keys.0.lock().unwrap().fail_read = Some(NativeSecretErrorKind::NotFound);
        assert_eq!(
            for_new_seal(data.clone(), keys.clone(), unexpected())
                .await
                .unwrap_err(),
            KeyRefusal::Missing
        );
        keys.0.lock().unwrap().fail_read = None;
        let repeated: Present = Box::new(move |_, key| {
            offered
                .lock()
                .unwrap()
                .as_ref()
                .is_some_and(|previous| previous.as_str() == key)
        });
        let key = for_new_seal(data.clone(), keys.clone(), Some(repeated)).await?;
        assert!(pending.marker.id == key.id());
        assert!(Retained::inspect(&data)?.unwrap().marker.confirmed);
        assert_eq!(keys.0.lock().unwrap().installs, 1);
        Ok(())
    })
    .await
}

#[test]
fn existing_backup_identity_recovers_in_a_fresh_directory_without_native_access()
-> anyhow::Result<()> {
    let source = Fake::default();
    let original = DirectoryKey::create(&source)?;
    let id = original.id();
    assert!(id.resolve(&source, None)?.0 == original.0);
    let fresh = test_support::tempdir()?;
    let descriptor = fresh.path().join("backup-identity.json");
    let bytes = serde_json::to_vec(&id)?;
    files::write(&descriptor, &bytes)?;
    let id: KeyId = serde_json::from_slice(&files::read_bytes(&descriptor, 512)?)?;
    let unused = Fake::default();
    unused.0.lock().unwrap().fail_read = Some(NativeSecretErrorKind::Unavailable);
    let recovered = id.resolve(&unused, Some(original.recovery()))?;
    assert!(recovered.0 == original.0);
    let other = DirectoryKey::create(&Fake::default())?;
    let mut malformed = original.recovery();
    malformed.replace_range(PREFIX.len()..PREFIX.len() + 1, "#");
    for text in [
        other.recovery(),
        Zeroizing::new(PREFIX.to_owned()),
        Zeroizing::new(String::new()),
        malformed,
    ] {
        let error = id.resolve(&unused, Some(text)).unwrap_err();
        assert_eq!(error, KeyRefusal::Wrong);
        assert!(!format!("{error:?} {error}").contains(PREFIX));
    }
    assert_eq!(unused.0.lock().unwrap().calls, 0);
    assert!(!fresh.path().join(ROOT).exists());
    assert_eq!(fs::read(&descriptor)?, bytes);
    assert_eq!(
        id.resolve(&unused, None).unwrap_err(),
        KeyRefusal::Unavailable
    );
    Ok(())
}

#[tokio::test]
async fn failed_creation_or_readback_never_offers_or_publishes_a_key() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        for readback in [false, true] {
            let root = test_support::tempdir()?;
            let data = retained(root.path())?;
            let keys = Fake::default();
            let expected = if readback {
                keys.0.lock().unwrap().fail_read = Some(NativeSecretErrorKind::Unavailable);
                KeyRefusal::Unavailable
            } else {
                keys.0.lock().unwrap().fail_install = Some(NativeSecretErrorKind::Denied);
                KeyRefusal::Denied
            };
            assert_eq!(
                for_new_seal(data.clone(), keys.clone(), unexpected())
                    .await
                    .unwrap_err(),
                expected
            );
            assert!(Retained::inspect(&data)?.is_none());
            assert!(!root.path().join("memory").exists());
            assert_eq!(keys.0.lock().unwrap().installs, usize::from(readback));
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn existing_or_pending_failures_never_overwrite_the_marker_or_key() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let data = retained(root.path())?;
        let keys = Fake::default();
        let original = for_new_seal(data.clone(), keys.clone(), accepted()).await?;
        let record = data.path().join(ROOT).join(RECORD);
        let before = fs::read(&record)?;
        for (failure, expected) in [
            (NativeSecretErrorKind::NotFound, KeyRefusal::Missing),
            (NativeSecretErrorKind::Denied, KeyRefusal::Denied),
            (NativeSecretErrorKind::Unavailable, KeyRefusal::Unavailable),
            (NativeSecretErrorKind::Corrupt, KeyRefusal::Wrong),
            (NativeSecretErrorKind::Stale, KeyRefusal::Changed),
        ] {
            keys.0.lock().unwrap().fail_read = Some(failure);
            let error = for_new_seal(data.clone(), keys.clone(), unexpected())
                .await
                .unwrap_err();
            assert_eq!(error, expected);
            assert!(!format!("{error:?} {error}").contains(&original.recovery()[PREFIX.len()..]));
            assert_eq!(original.id().resolve(&keys, None).unwrap_err(), expected);
            assert_eq!(fs::read(&record)?, before);
        }
        keys.0.lock().unwrap().fail_read = None;
        for invalid in [vec![1; 31], vec![1; 32]] {
            {
                let mut state = keys.0.lock().unwrap();
                let (_, item) = state.item.as_mut().unwrap();
                *item = NativeSecretRecord::new(item.generation(), invalid)?;
            }
            assert_eq!(
                for_new_seal(data.clone(), keys.clone(), None)
                    .await
                    .unwrap_err(),
                KeyRefusal::Wrong
            );
            assert!(original.id().resolve(&keys, Some(original.recovery()))?.0 == original.0);
        }
        assert_eq!(keys.0.lock().unwrap().installs, 1);
        assert_eq!(fs::read(&record)?, before);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn acknowledgement_rechecks_both_marker_and_native_key() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        for change_key in [true, false] {
            let root = test_support::tempdir()?;
            let data = retained(root.path())?;
            let keys = Fake::default();
            let changed = keys.clone();
            let handle = data.clone();
            let present: Present = Box::new(move |_, _| {
                if change_key {
                    changed.0.lock().unwrap().item = None;
                } else {
                    let mut pending = Retained::inspect(&handle).unwrap().unwrap();
                    pending.marker.id = KeyId([53; 32]);
                    pending.marker.write(&pending.root).unwrap();
                }
                true
            });
            let failure = for_new_seal(data.clone(), keys.clone(), Some(present))
                .await
                .unwrap_err();
            assert_eq!(
                failure,
                if change_key {
                    KeyRefusal::Missing
                } else {
                    KeyRefusal::Changed
                }
            );
            assert!(!Retained::inspect(&data)?.unwrap().marker.confirmed);
            assert_eq!(keys.0.lock().unwrap().installs, 1);
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn damaged_or_missing_marker_never_reinitializes_an_existing_directory() -> anyhow::Result<()>
{
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let data = retained(root.path())?;
        let keys = Fake::default();
        let original = for_new_seal(data.clone(), keys.clone(), accepted()).await?;
        let record = data.path().join(ROOT).join(RECORD);
        let calls = keys.0.lock().unwrap().calls;
        let unknown = Marker {
            id: original.id(),
            version: 2,
            confirmed: true,
        };
        for invalid in [serde_json::to_vec(&unknown)?, b"{}".to_vec(), vec![0; 513]] {
            files::write(&record, &invalid)?;
            assert_eq!(
                for_new_seal(data.clone(), keys.clone(), unexpected())
                    .await
                    .unwrap_err(),
                KeyRefusal::Changed
            );
            assert_eq!(fs::read(&record)?, invalid);
        }
        fs::remove_file(&record)?;
        assert_eq!(
            for_new_seal(data.clone(), keys.clone(), unexpected())
                .await
                .unwrap_err(),
            KeyRefusal::Changed
        );
        assert!(!record.exists());
        assert_eq!(keys.0.lock().unwrap().calls, calls);
        Ok(())
    })
    .await
}

#[cfg(unix)]
#[tokio::test]
async fn linked_marker_or_replaced_directory_cannot_select_a_native_key() -> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let root = test_support::tempdir()?;
        let path = root.path().join("data");
        let data = Arc::new(files::ensure_private_directory(&path)?);
        let keys = Fake::default();
        for_new_seal(data.clone(), keys.clone(), accepted()).await?;
        let prior = keys.0.lock().unwrap().calls;
        let record = path.join(ROOT).join(RECORD);
        let saved = root.path().join("saved");
        fs::rename(&record, &saved)?;
        symlink(&saved, &record)?;
        assert_eq!(
            for_new_seal(data.clone(), keys.clone(), unexpected())
                .await
                .unwrap_err(),
            KeyRefusal::Changed
        );
        fs::remove_file(&record)?;
        fs::rename(&saved, &record)?;
        fs::set_permissions(&record, fs::Permissions::from_mode(0o644))?;
        assert_eq!(
            for_new_seal(data.clone(), keys.clone(), unexpected())
                .await
                .unwrap_err(),
            KeyRefusal::Changed
        );
        fs::rename(&path, root.path().join("previous"))?;
        files::ensure_private_directory(&path)?;
        assert_eq!(
            for_new_seal(data, keys.clone(), unexpected())
                .await
                .unwrap_err(),
            KeyRefusal::Changed
        );
        assert_eq!(fs::read_dir(path)?.count(), 0);
        assert_eq!(keys.0.lock().unwrap().calls, prior);
        Ok(())
    })
    .await
}

#[test]
fn encrypted_fields_reject_other_addresses_stores_and_malformed_bytes() -> anyhow::Result<()> {
    let directory = DirectoryKey::create(&Fake::default())?;
    let values = Values::create(&directory, "instance", "scope")?;
    let encoded = serde_json::to_string(values.descriptor().unwrap())?;
    assert!(!encoded.contains(&directory.recovery()[PREFIX.len()..]));
    let stored: Descriptor = serde_json::from_str(&encoded)?;
    let reopened = stored.unlock(&directory, "instance", "scope")?;
    assert_eq!(format!("{stored:?}"), "Descriptor([wrapped])");
    assert!(stored.unlock(&directory, "other", "scope").is_err());
    assert!(stored.unlock(&directory, "instance", "elsewhere").is_err());
    assert!(
        stored
            .unlock(
                &DirectoryKey::create(&Fake::default())?,
                "instance",
                "scope"
            )
            .is_err()
    );
    let other = Values::create(&directory, "instance", "scope")?;
    let cells = [
        Cell::Message(1),
        Cell::Message(2),
        Cell::Origin(1),
        Cell::Derived(1),
        Cell::Continuation(1),
        Cell::Continuation(2),
        Cell::State(b"id"),
        Cell::Summary("id"),
        Cell::Label("id"),
        Cell::Legacy("id"),
        Cell::Fork("id"),
        Cell::Workspace("id"),
        Cell::User("id"),
        Cell::Terminal("id"),
        Cell::Attribution("id"),
    ];
    for (i, &cell) in cells.iter().enumerate() {
        let clear = "private-key-proof-森";
        let sealed = values.write(cell, clear)?.into_owned();
        assert_eq!(sealed.len(), values.stored_len(clear.len()));
        assert!(!sealed.contains(clear));
        assert_ne!(values.write(cell, clear)?, sealed);
        assert_eq!(reopened.read(cell, sealed.clone())?, clear);
        assert!(other.read(cell, sealed.clone()).is_err());
        for (j, &target) in cells.iter().enumerate() {
            if i != j {
                assert!(values.read(target, sealed.clone()).is_err());
            }
        }
        let mut altered = URL_SAFE_NO_PAD.decode(&sealed)?;
        altered[27] ^= 1;
        for malformed in [
            clear.to_owned(),
            String::new(),
            "AAAA".into(),
            sealed[2..].to_owned(),
            URL_SAFE_NO_PAD.encode(altered),
        ] {
            let error = values.read(cell, malformed).unwrap_err();
            assert!(!format!("{error:?}").contains(clear));
        }
        assert!(values.optional(cell, None)?.is_none());
    }
    let digest = "a".repeat(64);
    let witness = values.receipt("operation", &digest)?;
    assert_eq!(witness.len(), 64);
    assert_ne!(witness, digest);
    assert_eq!(reopened.receipt("operation", &digest)?, witness);
    assert_ne!(values.receipt("another", &digest)?, witness);
    assert_ne!(other.receipt("operation", &digest)?, witness);
    let plain = Values::default();
    assert!(plain.descriptor().is_none());
    assert_eq!(plain.receipt("operation", &digest)?, digest);
    for n in [0, 1, 2, 3, 4, 1023, 1024] {
        let clear = "x".repeat(n);
        let encoded = values.write(Cell::Label("a"), &clear)?;
        assert_eq!(encoded.len(), values.stored_len(n));
        assert_eq!(values.read(Cell::Label("a"), encoded.into_owned())?, clear);
        assert_eq!(plain.stored_len(n), n);
        assert!(matches!(
            plain.write(Cell::Label("a"), &clear)?,
            std::borrow::Cow::Borrowed(_)
        ));
        assert_eq!(plain.read(Cell::Label("a"), clear.clone())?, clear);
    }
    Ok(())
}

/// Builds an isolated sealed fixture without calling a host credential API.
pub(crate) async fn provision(
    options: &mut crate::store::OpenOptions,
) -> anyhow::Result<Arc<Zeroizing<String>>> {
    let provider = Fake::default();
    files::private_dir(&options.data_dir)?;
    let key = for_new_seal(retained(&options.data_dir)?, provider.clone(), accepted()).await?;
    options.sealing = Access {
        image: None,
        seal_new: true,
        recovery: None,
        provider: Some(Arc::new(provider)),
    };
    Ok(Arc::new(key.recovery()))
}

// Parent and deliberately interrupted child processes share only this
// synthetic account. Neither a file nor an environment variable carries it.
pub(crate) fn for_interruption(
    options: &mut crate::store::OpenOptions,
    initialize: bool,
) -> anyhow::Result<()> {
    let key = DirectoryKey(Zeroizing::new([0x38; 32]));
    let provider = Fake::default();
    let generation = NativeSecretGeneration::new(*Uuid::new_v4().as_bytes())?;
    let item = NativeSecretRecord::new(generation, key.0.to_vec())?;
    provider.install(&NativeSecretAccount::from_digest(key.id().0), &item)?;
    if initialize {
        let data = retained(&options.data_dir)?;
        let lock = data.lock_file(OsStr::new(LOCK))?;
        lock.try_lock()?;
        let mut current = Retained::publish_pending(&data, &lock, key.id())?;
        current.marker.confirmed = true;
        current.marker.write(&current.root)?;
        current.check(&data, &lock)?;
        files::release_lock(lock);
    }
    options.sealing.provider = Some(Arc::new(provider));
    Ok(())
}

#[tokio::test]
async fn owner_admission_checks_the_key_before_startup_and_ignores_plain_identities()
-> anyhow::Result<()> {
    kuru_memory::test_support::closing(async {
        test_support::warm_runtime_cache().await?;
        let root = test_support::tempdir()?;
        let limit = test_support::fixture_deadline(2, 3);
        let outcome = tokio::time::timeout(limit, Box::pin(admission(root.path())))
            .await
            .map_err(|_| anyhow::anyhow!("checking sealed and plain owner admission timed out"))
            .and_then(|result| result);
        root.release(outcome)
    })
    .await
}

async fn admission(root: &Path) -> anyhow::Result<()> {
    use crate::store::{MemoryStore, project_directory};
    use test_support::engine_contract::{needles, scan};

    let unread = Fake::default();
    unread.0.lock().unwrap().fail_read = Some(NativeSecretErrorKind::Unavailable);
    let mut options =
        test_support::warmed_open_options(root.join("data"), format!("project/{:064x}", 17))
            .await?;
    options.sealing.provider = Some(Arc::new(unread.clone()));
    let store = MemoryStore::open(options.clone()).await?;
    store.close().await?;
    options.sealing.seal_new = true;
    MemoryStore::open(options.clone()).await?.close().await?;
    assert_eq!(unread.0.lock().unwrap().calls, 0);

    options.project_scope = format!("project/{:064x}", 18);
    let recovery = provision(&mut options).await?;
    let store = MemoryStore::open(options.clone()).await?;
    test_support::closing::register(store.server_for_teardown());
    let revision = store.revision().await?;
    store.close().await?;
    options.sealing.seal_new = false;
    let dir = project_directory(&options.data_dir, &options.project_scope)?;
    let (before, hits) = scan(&dir, &needles("recovery key", recovery.as_str()))?;
    assert!(hits.is_empty());

    for (failure, expected) in [
        (NativeSecretErrorKind::NotFound, KeyRefusal::Missing),
        (NativeSecretErrorKind::Denied, KeyRefusal::Denied),
        (NativeSecretErrorKind::Unavailable, KeyRefusal::Unavailable),
        (NativeSecretErrorKind::Corrupt, KeyRefusal::Wrong),
    ] {
        unread.0.lock().unwrap().fail_read = Some(failure);
        let mut blocked = options.clone();
        blocked.sealing.provider = Some(Arc::new(unread.clone()));
        let error = MemoryStore::open(blocked).await.expect_err("key refusal");
        assert_eq!(
            error.downcast_ref::<KeyRefusal>(),
            Some(&expected),
            "{error:#}"
        );
        assert_eq!(scan(&dir, &[])?.0, before);
    }
    let store = MemoryStore::open(options.clone()).await?;
    test_support::closing::register(store.server_for_teardown());
    assert_eq!(store.revision().await?, revision);
    store.close().await?;

    options.sealing = Access {
        recovery: Some(Arc::new(DirectoryKey::create(&Fake::default())?.recovery())),
        ..Default::default()
    };
    let error = MemoryStore::open(options.clone())
        .await
        .expect_err("wrong recovery");
    assert_eq!(error.downcast_ref::<KeyRefusal>(), Some(&KeyRefusal::Wrong));
    options.sealing.recovery = Some(recovery.clone());
    assert!(!format!("{options:?}").contains(recovery.as_str()));
    let store = MemoryStore::open(options).await?;
    test_support::closing::register(store.server_for_teardown());
    assert_eq!(store.revision().await?, revision);
    store.close().await
}
