use super::*;
use crate::AuthManager;

fn account(root: &std::path::Path) -> Result<Store> {
    let project = root.join("workspace");
    std::fs::create_dir(&project)?;
    Store::new(root.join("data"), project)
}

fn sample() -> Result<Record> {
    Record::new(Some(Session {
        access_token: "synthetic-access".into(),
        refresh_token: "synthetic-refresh".into(),
        id_token: "synthetic-id".into(),
        account_id: "test-account".into(),
        expires_at: u64::MAX,
        session_id: "test-session".into(),
        generation: 1,
        refresh_pending: false,
    }))
}

#[tokio::test]
async fn an_earlier_native_selection_never_commits_a_file_after_facility_loss() -> Result<()> {
    let root = tempfile::tempdir()?;
    let store = account(root.path())?;
    let lease = store.lease(true, Duration::from_secs(5)).await?.unwrap();
    assert!(lease.read().await?.is_none());
    let error = lease.install(&sample()?, true).await.unwrap_err();
    assert_eq!(error.downcast_ref(), Some(&CredentialIssue::Unavailable));
    assert!(!store.path().join(RECORD).try_exists()?);
    Ok(())
}

#[tokio::test]
async fn copied_native_markers_and_replaced_leased_slots_refuse_before_access() -> Result<()> {
    let root = tempfile::tempdir()?;
    let origin = account(root.path())?;
    let directory = origin.directory(true)?.unwrap();
    let bytes = serde_json::to_vec(&Marker::new(directory.identity(), &sample()?))?;
    file::publish(&directory, &bytes)?;
    // No service in this isolated test. Even the original binding disallows fallback.
    assert_eq!(
        origin.inspect().err().unwrap().downcast_ref(),
        Some(&CredentialIssue::Unavailable)
    );

    let other = tempfile::tempdir()?;
    let mut copy = account(other.path())?;
    let directory = copy.directory(true)?.unwrap();
    file::publish(&directory, &bytes)?;
    copy.host = Host::Refuse(CredentialIssue::Denied);
    assert_eq!(
        copy.inspect().err().unwrap().downcast_ref(),
        Some(&CredentialIssue::Foreign)
    );
    copy.host = Host::Absent;
    file::publish(&directory, &sample()?.encode()?)?;
    let lease = copy.lease(false, Duration::from_secs(5)).await?.unwrap();
    lease.read().await?;
    let replacement = Record::new(None)?;
    file::publish(&directory, &replacement.encode()?)?;
    assert!(lease.write(&sample()?).await.is_err());
    assert!(copy.read()? == Some(replacement));
    Ok(())
}

/// Unix hosts can give a filesystem a new device number at each restart.
/// Windows volume serial numbers persist, so a new one is another volume.
#[test]
fn a_marker_outlives_a_new_device_number_but_not_another_directory() -> Result<()> {
    let root = tempfile::tempdir()?;
    let directory = account(root.path())?.directory(true)?.unwrap().identity();
    let marker = Marker::new(directory, &sample()?);
    assert!(marker.binds(directory)?);
    for volume in [0, 1, u64::MAX] {
        assert_eq!(
            marker.binds(directory.on_volume(volume))?,
            cfg!(unix),
            "volume {volume}"
        );
    }
    let other = tempfile::tempdir()?;
    let other = account(other.path())?.directory(true)?.unwrap().identity();
    assert!(!marker.binds(other)?);
    Ok(())
}

#[tokio::test]
async fn passive_status_and_explicit_api_access_do_not_activate_a_file_or_repair_a_marker()
-> Result<()> {
    let root = tempfile::tempdir()?;
    let mut store = account(root.path())?;
    let directory = store.directory(true)?.unwrap();
    let record = sample()?;
    file::publish(&directory, &record.encode()?)?;
    store.host = Host::Refuse(CredentialIssue::Locked);
    let manager = AuthManager::with_store(store, Some("synthetic-key".into()))?;
    let status = manager.status().await?;
    assert!(status.authenticated);
    assert_eq!(
        status.credential_location,
        Some(CredentialLocation::PrivateFile)
    );
    assert!(manager.observation_credentials()?.is_some());
    assert!(
        manager
            .credentials(AuthRoute::ApiKey)
            .await?
            .account_id()
            .is_none()
    );
    let error = manager.credentials(AuthRoute::Chatgpt).await.err().unwrap();
    assert_eq!(error.downcast_ref(), Some(&CredentialIssue::Locked));
    assert!(!directory.path().join(LOCK).try_exists()?);
    let bytes = serde_json::to_vec(&Marker::new(directory.identity(), &record))?;
    file::publish(&directory, &bytes)?;
    assert_eq!(
        manager.status().await.unwrap_err().downcast_ref(),
        Some(&CredentialIssue::Locked)
    );
    assert!(
        manager
            .credentials(AuthRoute::ApiKey)
            .await?
            .account_id()
            .is_none()
    );
    assert!(manager.logout().await.is_err());
    assert!(std::fs::read(directory.path().join(RECORD))? == bytes);
    Ok(())
}

#[tokio::test]
async fn logout_can_clear_legacy_damage_but_never_replaces_an_unknown_binding() -> Result<()> {
    let root = tempfile::tempdir()?;
    let store = account(root.path())?;
    let directory = store.directory(true)?.unwrap();
    let manager = AuthManager::with_store(store, None)?;
    let damaged = br#"{"schema_version":2,"native":"private-placeholder"}"#;
    file::publish(&directory, damaged)?;
    let error = manager.logout().await.unwrap_err();
    assert_eq!(error.downcast_ref(), Some(&CredentialIssue::Invalid));
    assert!(!format!("{error:#}").contains("private-placeholder"));
    assert_eq!(std::fs::read(directory.path().join(RECORD))?, damaged);
    file::publish(&directory, br#"{"schema_version":1,"session":{}}"#)?;
    manager.logout().await?;
    assert!(!manager.status().await?.authenticated);
    Ok(())
}

#[test]
fn cleanup_never_removes_unknown_candidates_or_unrelated_names() -> Result<()> {
    use std::io::Write;
    let root = tempfile::tempdir()?;
    let directory = account(root.path())?.directory(true)?.unwrap();
    let unrelated = OsStr::new("credentials-other.tmp");
    directory.create_new(unrelated)?.write_all(b"keep")?;
    let name = OsStr::new("credentials-abcdefghijklmnop0123456789abcdef.tmp");
    directory.create_new(name)?.write_all(b"unrecognized")?;
    let error = file::remove_candidates(&directory).unwrap_err();
    assert!(!format!("{error:#}").contains("synthetic"));
    directory.remove_file(name, directory.read(name)?)?;
    directory
        .create_new(name)?
        .write_all(&sample()?.encode()?)?;
    file::remove_candidates(&directory)?;
    assert!(directory.read(name).is_err());
    assert!(directory.read(unrelated).is_ok());
    Ok(())
}

/// Earlier versions left the candidate behind when a write failed partway.
#[test]
fn cleanup_removes_a_record_that_an_earlier_version_only_partly_wrote() -> Result<()> {
    use std::io::Write;
    let root = tempfile::tempdir()?;
    let directory = account(root.path())?.directory(true)?.unwrap();
    let name = OsStr::new("credentials-abcdefghijklmnop0123456789abcdef.tmp");
    let whole = sample()?.encode()?;
    for length in [0, 1, whole.len() / 2, whole.len() - 1] {
        directory.create_new(name)?.write_all(&whole[..length])?;
        file::remove_candidates(&directory).with_context(|| format!("{length} bytes"))?;
        assert!(directory.read(name).is_err());
    }
    for unknown in [
        &b"{\"schema_version\":1,\"other\":"[..],
        b"\0\0\0\0",
        b"[1,",
    ] {
        directory.create_new(name)?.write_all(unknown)?;
        assert!(file::remove_candidates(&directory).is_err());
        directory.remove_file(name, directory.read(name)?)?;
    }
    Ok(())
}
