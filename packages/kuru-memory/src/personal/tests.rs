use super::*;
use crate as kuru_memory;
use crate::test_support;
use std::fs;

fn data_at(path: &Path) -> Result<Arc<Directory>> {
    Ok(Arc::new(files::directory(path)?))
}

fn entries(directory: &Path) -> Result<Vec<std::ffi::OsString>> {
    let mut entries = fs::read_dir(directory)?
        .map(|entry| entry.map(|item| item.file_name()))
        .collect::<std::io::Result<Vec<_>>>()?;
    entries.sort();
    Ok(entries)
}

fn refusal<T>(result: Result<T>, expected: PersonalRefusal) -> Result<()> {
    let error = result
        .err()
        .context("personal memory unexpectedly admitted")?;
    assert_eq!(
        error.downcast_ref::<PersonalRefusal>(),
        Some(&expected),
        "{error:#}"
    );
    Ok(())
}

async fn refusal_without_creation(data: &Arc<Directory>, expected: PersonalRefusal) -> Result<()> {
    refusal(PersonalIdentity::inspect(data.clone()).await, expected)?;
    refusal(PersonalIdentity::initialize(data.clone()).await, expected)
}

#[tokio::test]
async fn two_private_initializers_agree_without_any_provider_database_or_project() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let data = data_at(root.path())?;
        let before = entries(data.path())?;
        assert!(PersonalIdentity::inspect(data.clone()).await?.is_none());
        assert_eq!(entries(data.path())?, before);

        let (a, b) = tokio::join!(
            PersonalIdentity::initialize(data.clone()),
            PersonalIdentity::initialize(data_at(root.path())?)
        );
        let (a, b) = (a?, b?);
        assert_eq!(a.scope(), b.scope());
        let scope = MemoryScope::parse(a.scope())?;
        assert_eq!(scope.kind(), kuru_core::MemoryScopeKind::Personal);
        assert_eq!(a.directory(), data.path().join(ROOT).join(scope.digest()));
        assert!(entries(a.directory())?.is_empty());
        assert!(!root.path().join("tools").exists());
        assert!(!root.path().join("memory").exists());
        let previous = a.scope().to_owned();
        drop((a, b));
        let reloaded = PersonalIdentity::inspect(data.clone())
            .await?
            .context("marker absent")?;
        reloaded.revalidate_async().await?;
        assert_eq!(reloaded.scope(), previous);
        assert_eq!(PersonalIdentity::initialize(data).await?.scope(), previous);

        let other = test_support::tempdir()?;
        let independent = PersonalIdentity::initialize(data_at(other.path())?).await?;
        assert_ne!(independent.scope(), previous);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn marker_damage_conflict_and_absence_preserve_every_retained_byte() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let data = data_at(root.path())?;
        let identity = PersonalIdentity::initialize(data.clone()).await?;
        let record = root.path().join(ROOT).join(RECORD);
        let original = fs::read(&record)?;
        let sentinel = identity.directory().join("earlier-store");
        fs::write(&sentinel, b"preserved")?;

        let extra = record.with_extension("other");
        fs::write(&extra, &original)?;
        refusal_without_creation(&data, PersonalRefusal::Ambiguous).await?;
        fs::remove_file(&extra)?;
        let other = test_support::tempdir()?;
        let other_identity = PersonalIdentity::initialize(data_at(other.path())?).await?;
        let conflicting = fs::read(other.path().join(ROOT).join(RECORD))?;
        fs::write(&record, &conflicting)?;
        refusal_without_creation(&data, PersonalRefusal::Mismatched).await?;
        assert_eq!(fs::read(&record)?, conflicting);
        refusal(
            identity.revalidate_async().await,
            PersonalRefusal::Mismatched,
        )?;
        other_identity.revalidate_async().await?;

        let mut invalid: Record = serde_json::from_slice(&original)?;
        invalid.format += 1;
        for damaged in [
            b"{".to_vec(),
            vec![0_u8; 513],
            serde_json::to_vec(&invalid)?,
        ] {
            fs::write(&record, &damaged)?;
            refusal_without_creation(&data, PersonalRefusal::Damaged).await?;
            assert_eq!(fs::read(&record)?, damaged);
        }
        fs::write(&record, &original)?;
        identity.revalidate_async().await?;
        fs::remove_file(&record)?;
        refusal_without_creation(&data, PersonalRefusal::Missing).await?;
        assert!(!record.exists());
        assert_eq!(fs::read(&sentinel)?, b"preserved");
        assert!(!root.path().join("tools").exists());
        Ok(())
    })
    .await
}

#[cfg(unix)]
#[tokio::test]
async fn stale_directories_and_marker_links_cannot_select_a_different_store() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let root = test_support::tempdir()?;
        let data = data_at(root.path())?;
        let identity = PersonalIdentity::initialize(data.clone()).await?;
        let personal = root.path().join(ROOT);
        let record = personal.join(RECORD);
        let saved = root.path().join("saved");
        fs::rename(&record, &saved)?;
        symlink(&saved, &record)?;
        refusal_without_creation(&data, PersonalRefusal::Damaged).await?;
        fs::remove_file(&record)?;
        fs::rename(&saved, &record)?;
        fs::set_permissions(&record, fs::Permissions::from_mode(0o644))?;
        refusal_without_creation(&data, PersonalRefusal::Damaged).await?;
        fs::set_permissions(&record, fs::Permissions::from_mode(0o600))?;
        identity.revalidate_async().await?;

        fs::rename(identity.directory(), &saved)?;
        symlink(&saved, identity.directory())?;
        refusal_without_creation(&data, PersonalRefusal::Mismatched).await?;
        fs::remove_file(identity.directory())?;
        files::ensure_private_directory(identity.directory())?;
        refusal(
            identity.revalidate_async().await,
            PersonalRefusal::Mismatched,
        )?;

        fs::rename(&personal, root.path().join("parked"))?;
        symlink(root.path().join("parked"), &personal)?;
        refusal_without_creation(&data, PersonalRefusal::Damaged).await?;
        fs::remove_file(&personal)?;
        Ok(())
    })
    .await
}
