use super::*;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct SyntheticItems {
    records: Arc<Mutex<Vec<(NativeSecretAccount, NativeSecretRecord)>>>,
    failure: Arc<Mutex<Option<(ItemOperation, ItemError)>>>,
    subscription: bool,
    during_chunk: Option<(NativeSecretAccount, NativeSecretRecord)>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum ItemOperation {
    Get,
    Create,
    Replace,
    Delete,
}

impl SyntheticItems {
    fn count(&self) -> usize {
        self.records.lock().unwrap().len()
    }

    fn fail(&self, operation: ItemOperation, error: ItemError) {
        *self.failure.lock().unwrap() = Some((operation, error));
    }

    fn check(&self, operation: ItemOperation) -> std::result::Result<(), ItemError> {
        match *self.failure.lock().unwrap() {
            Some((selected, error)) if selected == operation => Err(error),
            _ => Ok(()),
        }
    }
}

impl ItemStore for SyntheticItems {
    fn subscription(&self) -> bool {
        self.subscription
    }

    fn get(
        &mut self,
        account: &NativeSecretAccount,
    ) -> std::result::Result<Option<NativeSecretRecord>, ItemError> {
        self.check(ItemOperation::Get)?;
        if self
            .during_chunk
            .as_ref()
            .is_some_and(|(manifest, _)| manifest != account)
        {
            let (manifest, replacement) = self.during_chunk.take().unwrap();
            let mut records = self.records.lock().unwrap();
            records
                .iter_mut()
                .find(|(key, _)| key == &manifest)
                .unwrap()
                .1 = replacement;
        }
        Ok(self
            .records
            .lock()
            .unwrap()
            .iter()
            .find(|(candidate, _)| candidate == account)
            .map(|(_, record)| record.clone()))
    }

    fn create(
        &mut self,
        account: &NativeSecretAccount,
        record: &NativeSecretRecord,
    ) -> std::result::Result<(), ItemError> {
        self.check(ItemOperation::Create)?;
        let mut records = self.records.lock().unwrap();
        if records.iter().any(|(candidate, _)| candidate == account) {
            return Err(ItemError::Stale);
        }
        records.push((account.clone(), record.clone()));
        Ok(())
    }

    fn replace(
        &mut self,
        account: &NativeSecretAccount,
        expected: NativeSecretGeneration,
        record: &NativeSecretRecord,
    ) -> std::result::Result<(), ItemError> {
        self.check(ItemOperation::Replace)?;
        let mut records = self.records.lock().unwrap();
        let (_, current) = records
            .iter_mut()
            .find(|(candidate, _)| candidate == account)
            .ok_or(ItemError::Stale)?;
        if current.generation() != expected || record.generation() == expected {
            return Err(ItemError::Stale);
        }
        *current = record.clone();
        Ok(())
    }

    fn delete(
        &mut self,
        account: &NativeSecretAccount,
        expected: NativeSecretGeneration,
    ) -> std::result::Result<(), ItemError> {
        self.check(ItemOperation::Delete)?;
        let mut records = self.records.lock().unwrap();
        let position = records
            .iter()
            .position(|(candidate, record)| candidate == account && record.generation() == expected)
            .ok_or(ItemError::Stale)?;
        records.remove(position);
        Ok(())
    }
}

fn vault(
    store: SyntheticItems,
    manifest: &NativeSecretAccount,
    seed: [u8; 32],
) -> Vault<SyntheticItems> {
    Vault::new(store, manifest.clone(), seed)
}

#[test]
fn logout_checks_every_surviving_chunk_before_retiring_a_partial_generation() -> Result<()> {
    let mut items = SyntheticItems::default();
    let seed = [4; 32];
    let account = NativeSecretAccount::from_digest(seed);
    let mut active = vault(items.clone(), &account, seed);
    let owner = active.create(vec![7; MAX_NATIVE_SECRET_BYTES + 1])?;
    let neighbor = NativeSecretAccount::from_digest([5; 32]);
    let mut other = vault(items.clone(), &neighbor, [5; 32]);
    let unaffected = other.create(b"neighbor".to_vec())?;
    active.lose_first_chunk(owner)?;
    assert!(active.read().is_err());
    let partial = active.read_for_logout()?.unwrap();
    assert!(partial.generation == owner && partial.secret.is_none());

    let last = chunk_account(Family::Mcp, seed, owner, 1);
    let owned = items.get(&last).unwrap().unwrap();
    let foreign = NativeSecretRecord::new(native_generation()?, b"changed".to_vec()).unwrap();
    items.replace(&last, owned.generation(), &foreign).unwrap();
    assert!(active.read_for_logout().err().unwrap().is::<Changing>());
    assert!(items.get(&last).unwrap().unwrap().generation() == foreign.generation());
    items.replace(&last, foreign.generation(), &owned).unwrap();
    active.delete(partial.generation)?;
    assert!(active.read_for_logout()?.is_none());
    assert!(other.read()?.unwrap().generation() == unaffected);
    assert_eq!(items.count(), 2);
    other.delete(unaffected)?;
    assert_eq!(items.count(), 0);
    Ok(())
}

#[test]
fn missing_items_are_distinct_from_changed_generations() {
    for (kind, expected, description) in [
        (
            NativeSecretErrorKind::NotFound,
            ItemError::Missing,
            "missing",
        ),
        (NativeSecretErrorKind::Stale, ItemError::Stale, "changed"),
    ] {
        assert_eq!(item_error(kind), expected);
        assert!(
            AccessFailure {
                family: Family::Mcp,
                kind: expected
            }
            .to_string()
            .ends_with(description)
        );
    }
}

#[test]
fn native_store_denial_or_unavailability_never_falls_back_to_plaintext() {
    const SECRET: &[u8] = b"synthetic-private-token";
    for (failure, message) in [
        (
            ItemError::Denied,
            "native secret store denied the MCP OAuth credential operation",
        ),
        (
            ItemError::Unavailable,
            "native secret store is unavailable for MCP OAuth credentials",
        ),
    ] {
        // Denied models a locked or refused backend when the platform
        // reports NoStorageAccess. OS classification remains separate;
        // there is no file or session fallback here.
        for operation in [
            ItemOperation::Get,
            ItemOperation::Create,
            ItemOperation::Replace,
            ItemOperation::Delete,
        ] {
            let items = SyntheticItems::default();
            let seed = [0x51; 32];
            let manifest = NativeSecretAccount::from_digest(seed);
            let prior = if operation == ItemOperation::Replace {
                Some(
                    vault(items.clone(), &manifest, seed)
                        .create(SECRET.to_vec())
                        .unwrap(),
                )
            } else {
                None
            };
            if operation == ItemOperation::Delete {
                let pending = Manifest::PreparedCreate {
                    new: descriptor(Family::Mcp, SECRET).unwrap(),
                };
                let record =
                    manifest_record(Family::Mcp, native_generation().unwrap(), &pending).unwrap();
                items.clone().create(&manifest, &record).unwrap();
            }
            let before = items.records.lock().unwrap().clone();
            items.fail(operation, failure);
            let result: Result<()> = match operation {
                ItemOperation::Get | ItemOperation::Delete => {
                    vault(items.clone(), &manifest, seed).read().map(|_| ())
                }
                ItemOperation::Create => vault(items.clone(), &manifest, seed)
                    .create(SECRET.to_vec())
                    .map(|_| ()),
                ItemOperation::Replace => vault(items.clone(), &manifest, seed)
                    .replace(prior.unwrap(), b"replacement-private-token".to_vec())
                    .map(|_| ()),
            };
            let error = result.unwrap_err();
            assert_eq!(error.root_cause().to_string(), message);
            let diagnostic = format!("{error:#}");
            assert!(!diagnostic.contains("private-token"));
            assert!(items.records.lock().unwrap().as_slice() == before.as_slice());
            *items.failure.lock().unwrap() = None;
            let readable = vault(items.clone(), &manifest, seed).read().unwrap();
            if operation == ItemOperation::Replace {
                assert_eq!(readable.unwrap().secret(), SECRET);
            } else {
                assert!(readable.is_none());
            }
        }
    }
}

#[test]
fn manifest_bounds_and_every_interrupted_publication_phase_recover_exactly() {
    assert_eq!(DESCRIPTOR_BYTES, 53);
    assert_eq!(MAX_MANIFEST_BYTES, 124);
    assert_eq!(MAX_MANIFEST_BYTES + 36, 160);
    let maximum = vec![b'x'; MCP_BYTES];
    let largest = descriptor(Family::Mcp, &maximum).unwrap();
    assert_eq!(largest.chunks, 27);
    let second = descriptor(Family::Mcp, b"second").unwrap();
    assert_eq!(
        encode_manifest(
            Family::Mcp,
            &Manifest::PreparedReplace {
                old: largest.clone(),
                new: second,
            }
        )
        .len(),
        MAX_MANIFEST_BYTES
    );

    let items = SyntheticItems::default();
    let seed = [9; 32];
    let manifest = NativeSecretAccount::from_digest(seed);
    let old_bytes = vec![b'o'; MAX_NATIVE_SECRET_BYTES + 17];
    let first = vault(items.clone(), &manifest, seed)
        .create(old_bytes.clone())
        .unwrap();
    assert_eq!(items.count(), 3, "manifest plus two chunks");

    // A prepared replacement without complete new chunks rolls back and
    // retains the exact old readable generation.
    let incomplete_bytes = vec![b'i'; MAX_NATIVE_SECRET_BYTES + 1];
    let incomplete = descriptor(Family::Mcp, &incomplete_bytes).unwrap();
    {
        let mut vault = vault(items.clone(), &manifest, seed);
        let current = vault.recover().unwrap().unwrap();
        let Manifest::Stable(old) = current.state.clone() else {
            panic!("expected stable manifest")
        };
        vault
            .transition(
                current,
                Manifest::PreparedReplace {
                    old,
                    new: incomplete,
                },
            )
            .unwrap();
    }
    let recovered = vault(items.clone(), &manifest, seed)
        .read()
        .unwrap()
        .unwrap();
    assert_eq!(recovered.generation(), first);
    assert_eq!(recovered.secret(), old_bytes);
    assert_eq!(items.count(), 3);

    // A prepared replacement whose chunks are complete commits new, then
    // removes every retired old chunk before reaching stable-new.
    let next_bytes = vec![b'n'; MAX_NATIVE_SECRET_BYTES * 2 + 1];
    let next = descriptor(Family::Mcp, &next_bytes).unwrap();
    {
        let mut vault = vault(items.clone(), &manifest, seed);
        let current = vault.recover().unwrap().unwrap();
        let Manifest::Stable(old) = current.state.clone() else {
            panic!("expected stable manifest")
        };
        vault
            .transition(
                current,
                Manifest::PreparedReplace {
                    old,
                    new: next.clone(),
                },
            )
            .unwrap();
        vault.write_chunks(&next, &next_bytes).unwrap();
    }
    let recovered = vault(items.clone(), &manifest, seed)
        .read()
        .unwrap()
        .unwrap();
    assert_eq!(recovered.generation(), next.generation);
    assert_eq!(recovered.secret(), next_bytes);
    assert_eq!(items.count(), 4, "manifest plus three new chunks");

    // Once committed-new is visible, recovery can only finish retirement;
    // it never rolls back to the old generation.
    let final_bytes = vec![b'f'; MAX_NATIVE_SECRET_BYTES + 3];
    let final_descriptor = descriptor(Family::Mcp, &final_bytes).unwrap();
    {
        let mut vault = vault(items.clone(), &manifest, seed);
        let current = vault.recover().unwrap().unwrap();
        let Manifest::Stable(old) = current.state.clone() else {
            panic!("expected stable manifest")
        };
        let prepared = vault
            .transition(
                current,
                Manifest::PreparedReplace {
                    old: old.clone(),
                    new: final_descriptor.clone(),
                },
            )
            .unwrap();
        vault.write_chunks(&final_descriptor, &final_bytes).unwrap();
        vault
            .transition(
                prepared,
                Manifest::CommittedNew {
                    new: final_descriptor.clone(),
                    retired: old,
                },
            )
            .unwrap();
    }
    let recovered = vault(items.clone(), &manifest, seed)
        .read()
        .unwrap()
        .unwrap();
    assert_eq!(recovered.generation(), final_descriptor.generation);
    assert_eq!(recovered.secret(), final_bytes);
    assert_eq!(items.count(), 3, "manifest plus two final chunks");

    assert!(
        vault(items.clone(), &manifest, seed)
            .replace(first, b"stale-refresh".to_vec())
            .is_err()
    );
    assert_eq!(
        vault(items.clone(), &manifest, seed)
            .read()
            .unwrap()
            .unwrap()
            .secret(),
        final_bytes
    );

    // Committed deletion makes absence authoritative before chunk cleanup.
    {
        let mut vault = vault(items.clone(), &manifest, seed);
        let current = vault.recover().unwrap().unwrap();
        let Manifest::Stable(retired) = current.state.clone() else {
            panic!("expected stable manifest")
        };
        vault
            .transition(current, Manifest::CommittedDelete { retired })
            .unwrap();
    }
    assert!(
        vault(items.clone(), &manifest, seed)
            .read()
            .unwrap()
            .is_none()
    );
    assert_eq!(items.count(), 0, "manifest and retired chunks removed");
    assert!(!format!("{recovered:?}").contains("ffff"));
}

#[test]
fn prepared_collision_preserves_foreign_record_and_does_not_strand_manifest() {
    let items = SyntheticItems::default();
    let seed = [17; 32];
    let manifest = NativeSecretAccount::from_digest(seed);
    let bytes = vec![b'p'; MAX_NATIVE_SECRET_BYTES + 1];
    let prepared = descriptor(Family::Mcp, &bytes).unwrap();
    let expected = native_secret_generation(Family::Mcp, prepared.generation).unwrap();
    let first_account = chunk_account(Family::Mcp, seed, prepared.generation, 0);
    let second_account = chunk_account(Family::Mcp, seed, prepared.generation, 1);
    let first =
        NativeSecretRecord::new(expected, bytes[..MAX_NATIVE_SECRET_BYTES].to_vec()).unwrap();
    let foreign_generation = NativeSecretGeneration::new([0x5a; 16]).unwrap();
    assert_ne!(foreign_generation, expected);
    let foreign = NativeSecretRecord::new(foreign_generation, b"foreign".to_vec()).unwrap();

    {
        let mut vault = vault(items.clone(), &manifest, seed);
        let native_generation = native_generation().unwrap();
        vault
            .store
            .create(
                &manifest,
                &manifest_record(
                    Family::Mcp,
                    native_generation,
                    &Manifest::PreparedCreate {
                        new: prepared.clone(),
                    },
                )
                .unwrap(),
            )
            .unwrap();
        vault.store.create(&first_account, &first).unwrap();
        vault.store.create(&second_account, &foreign).unwrap();
        assert!(vault.write_chunks(&prepared, &bytes).is_err());
    }

    assert!(
        vault(items.clone(), &manifest, seed)
            .read()
            .unwrap()
            .is_none()
    );
    let records = items.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert!(
        records
            .iter()
            .any(|(account, record)| { account == &second_account && record == &foreign })
    );
    drop(records);

    let later = b"later credential".to_vec();
    let generation = vault(items.clone(), &manifest, seed)
        .create(later.clone())
        .unwrap();
    let loaded = vault(items.clone(), &manifest, seed)
        .read()
        .unwrap()
        .unwrap();
    assert_eq!(loaded.generation(), generation);
    assert_eq!(loaded.secret(), later);
    assert!(
        items
            .records
            .lock()
            .unwrap()
            .iter()
            .any(|(account, record)| { account == &second_account && record == &foreign })
    );
}

fn subscription() -> Vault<SyntheticItems> {
    let seed = [0x36; 32];
    Vault::new(
        SyntheticItems {
            subscription: true,
            ..Default::default()
        },
        NativeSecretAccount::from_digest(seed),
        seed,
    )
}

#[test]
fn families_preserve_legacy_mcp_wire_addresses_and_refuse_transfers() {
    let seed = [7; 32];
    let generation = Generation([11; 16]);
    let legacy_digest = Sha256::new()
        .chain_update(b"kuru.mcp.oauth.chunk.v1\0")
        .chain_update(seed)
        .chain_update(generation.0)
        .chain_update([9])
        .finalize();
    let legacy = NativeSecretAccount::from_digest(legacy_digest.into());
    assert_eq!(chunk_account(Family::Mcp, seed, generation, 9), legacy);
    assert_ne!(
        chunk_account(Family::Subscription, seed, generation, 9),
        legacy
    );
    let old = [
        b"KURU-MCP-CRED-v1".as_slice(),
        &[1, 1],
        &[11; 16],
        &3u32.to_be_bytes(),
        &[7; 32],
        &[1],
    ]
    .concat();
    let manifest = decode_manifest(Family::Mcp, &old).unwrap();
    assert_eq!(encode_manifest(Family::Mcp, &manifest), old);
    assert!(decode_manifest(Family::Subscription, &old).is_err());
    assert!(
        decode_manifest(
            Family::Mcp,
            &encode_manifest(Family::Subscription, &manifest)
        )
        .is_err()
    );
}

#[test]
fn full_subscription_generation_is_bounded_and_missing_chunks_refuse_the_read() {
    let mut vault = subscription();
    let secret = vec![0xa3; SUBSCRIPTION_BYTES];
    assert!(descriptor(Family::Mcp, &secret[..MCP_BYTES + 1]).is_err());
    assert!(vault.create(vec![0xa3; SUBSCRIPTION_BYTES + 1]).is_err());
    assert_eq!(vault.store.count(), 0);
    let generation = vault.create(secret.clone()).unwrap();
    assert_eq!(vault.store.count(), Family::Subscription.chunks() + 1);
    let held = vault.read_checked(false).unwrap().unwrap();
    assert_eq!(held.secret(), secret);
    assert_eq!(held.generation(), generation);
    let missing = chunk_account(Family::Subscription, vault.account_seed, generation, 0);
    vault
        .store
        .records
        .lock()
        .unwrap()
        .retain(|(key, _)| key != &missing);
    let message = vault.read_checked(false).unwrap_err().to_string();
    assert_eq!(message, "ChatGPT credential chunks are incomplete");
    assert!(vault.read().is_err());
}

#[test]
fn passive_reads_neither_repair_an_intent_nor_accept_a_concurrent_change() {
    let mut vault = subscription();
    let secret = b"private subscription credentials";
    let old_generation = vault.create(secret.to_vec()).unwrap();
    let current = vault.load().unwrap().unwrap();
    let replacement = manifest_record(
        Family::Subscription,
        native_generation().unwrap(),
        &current.state,
    )
    .unwrap();
    vault.store.during_chunk = Some((vault.manifest_account.clone(), replacement));
    assert!(vault.read_checked(false).unwrap_err().is::<Changing>());

    // The other writer can also have retired the old chunks by now.
    let mut retired = subscription();
    let generation = retired.create(secret.to_vec()).unwrap();
    let current = retired.load().unwrap().unwrap();
    let replacement = manifest_record(
        Family::Subscription,
        native_generation().unwrap(),
        &current.state,
    )
    .unwrap();
    let chunk = chunk_account(Family::Subscription, retired.account_seed, generation, 0);
    let mut records = retired.store.records.lock().unwrap();
    records.retain(|(key, _)| key != &chunk);
    drop(records);
    retired.store.during_chunk = Some((retired.manifest_account.clone(), replacement));
    assert!(retired.read_checked(false).unwrap_err().is::<Changing>());

    let current = vault.load().unwrap().unwrap();
    let Manifest::Stable(old) = current.state.clone() else {
        panic!("expected stable manifest")
    };
    let new = descriptor(Family::Subscription, b"interrupted replacement").unwrap();
    let pending = vault
        .transition(current, Manifest::PreparedReplace { old, new })
        .unwrap();
    assert!(vault.read_checked(false).unwrap_err().is::<Changing>());
    assert!(vault.load().unwrap().as_ref() == Some(&pending));
    let restored = vault.read().unwrap().unwrap();
    assert_eq!(restored.generation(), old_generation);
    assert_eq!(restored.secret(), secret);
    let new = vault
        .replace(old_generation, b"complete replacement".to_vec())
        .unwrap();
    assert!(vault.delete(old_generation).is_err());
    vault.delete(new).unwrap();
    assert_eq!(vault.store.count(), 0);
}

#[test]
fn refused_subscription_access_retains_the_error_class_with_no_secret() {
    for denied in [ItemError::Locked, ItemError::Denied, ItemError::Unavailable] {
        let mut vault = subscription();
        vault.store.fail(ItemOperation::Create, denied);
        let error = vault.create(b"never include this".to_vec()).unwrap_err();
        assert_eq!(error.downcast_ref::<AccessFailure>().unwrap().kind, denied);
        assert!(!format!("{error:?} {error}").contains("never include this"));
        assert!(error.to_string().contains("ChatGPT"));
        assert_eq!(vault.store.count(), 0);
    }
}
