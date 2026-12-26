use std::{io::Cursor, path::PathBuf};

use super::*;
use crate as kuru_memory;
use crate::{
    BackupCancellation, MemoryStore, SealStatus,
    service::{canonical_project_scope, service_arguments, spawn_service},
    test_support,
};
use serde_json::json;
use uuid::Uuid;

fn other_key() -> String {
    format!("kuru1-{}", "A".repeat(43))
}

fn sample(root: &Path) -> OpenOptions {
    OpenOptions::new(root.to_owned(), format!("project/{}", "1".repeat(64)))
}

#[tokio::test]
async fn the_lifetime_pipe_consumes_one_input_only_when_requested() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let mut options = sample(root.path());
        let token = Uuid::new_v4();
        options.starter_token = Some(token);
        let ordinary = service_arguments(&options, root.path(), Some(token));
        ensure!(flag(&options) == WATCH);
        ensure!(Watch::take(&mut ordinary.clone()).is_none());

        options.request_sealed_creation(None).await?;
        ensure!(flag(&options) == SEAL_NEW);
        let mut args = ordinary.clone();
        args.push(flag(&options).into());
        ensure!(Watch::take(&mut args) == Some(Watch::SealNew) && args == ordinary);
        let done = Arc::new(Notify::new());
        Watch::SealNew
            .observe(&mut options, std::io::empty(), done.clone())
            .await?;
        tokio::time::timeout(Duration::from_secs(3), done.notified()).await?;
        ensure!(options.sealing.seal_new && options.sealing.recovery.is_none());
        ensure!(options.recover_with("short".to_owned()).is_err());

        let secret = other_key();
        for frame in [
            Vec::new(),
            secret.as_bytes()[..RECOVERY_BYTES - 1].to_vec(),
            vec![255; RECOVERY_BYTES],
        ] {
            let error = Watch::Recover
                .observe(&mut options, Cursor::new(frame), Arc::new(Notify::new()))
                .await
                .unwrap_err();
            ensure!(error.downcast_ref::<Refusal>() == Some(&Refusal::Wrong));
            ensure!(options.sealing.recovery.is_none());
        }
        Watch::Recover
            .observe(&mut options, Cursor::new(secret.clone()), done.clone())
            .await?;
        tokio::time::timeout(Duration::from_secs(3), done.notified()).await?;
        ensure!(!options.sealing.seal_new && flag(&options) == RECOVER);
        ensure!(!format!("{options:?}").contains(&secret));
        ensure!(service_arguments(&options, root.path(), Some(token)) == ordinary);
        ensure!(options.request_sealed_creation(None).await.is_err());
        let mut personal = sample(root.path());
        personal.project_scope = personal.project_scope.replace("project/", "personal/");
        ensure!(personal.recover_with(secret).is_err());
        ensure!(personal.request_sealed_creation(None).await.is_err());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn key_diagnostics_are_bounded_typed_and_consumed_only_by_the_matching_starter() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let options = sample(root.path());
        let directory = EndpointRecord::directory(&options.data_dir, &options.project_scope)?;
        let token = Uuid::new_v4();
        let tag = activity::activity_tag(&token);
        let path = directory.join(REFUSAL);
        for cause in [
            Refusal::Missing,
            Refusal::Denied,
            Refusal::Unavailable,
            Refusal::Wrong,
            Refusal::Changed,
            Refusal::Busy,
            Refusal::Unconfirmed,
            Refusal::NotSealed,
        ] {
            report(&directory, &tag, cause).await;
            let body = files::read_bytes(&path, 256)?;
            ensure!(serde_json::from_slice::<(String, Refusal)>(&body)? == (tag.clone(), cause));
            ensure!(!std::str::from_utf8(&body)?.contains(&token.to_string()));
            ensure!(refusal(&options, Uuid::new_v4()).await.is_none());
            ensure!(refusal(&options, token).await == Some(cause));
            ensure!(!path.try_exists()?);
        }
        for invalid in [b"invalid".to_vec(), vec![0; 257]] {
            files::write(&path, &invalid)?;
            ensure!(refusal(&options, token).await.is_none());
            ensure!(files::read_bytes(&path, 512)? == invalid);
        }
        Ok(())
    })
    .await
}

async fn fixture(path: &Path) -> Result<(PathBuf, OpenOptions)> {
    let project = path.join("project");
    files::private_dir(&project)?;
    let project = project.canonicalize()?;
    let options =
        test_support::warmed_open_options(path.join("data"), canonical_project_scope(&project)?)
            .await?;
    files::private_dir(&options.data_dir)?;
    Ok((project, options))
}

async fn open(options: &OpenOptions, project: &Path) -> Result<MemoryStore> {
    let (_, opening) = MemoryStore::open_managed_observed(
        options.clone(),
        project.to_owned(),
        crate::store::test_supervisor()?,
    );
    Box::pin(opening).await
}

async fn denied(options: &OpenOptions, project: &Path, reason: Refusal) -> Result<()> {
    match open(options, project).await {
        Ok(memory) => {
            memory.close().await?;
            anyhow::bail!("unexpected owner admission");
        }
        Err(error) => {
            ensure!(
                error.downcast_ref::<Refusal>() == Some(&reason),
                "{error:#}"
            );
            ensure!(!format!("{error:?}").contains("kuru1-"));
        }
    }
    Ok(())
}

#[tokio::test]
async fn first_sealing_fails_unattended_and_existing_plain_memory_stays_plain() -> Result<()> {
    kuru_memory::test_support::closing(async {
        test_support::warm_runtime_cache().await?;
        let root = test_support::tempdir()?;
        let result = tokio::time::timeout(
            test_support::fixture_deadline(1, 3),
            Box::pin(existing(root.path())),
        )
        .await?;
        root.release(result)
    })
    .await
}

async fn existing(path: &Path) -> Result<()> {
    let (project, plain) = fixture(path).await?;
    let mut policy = plain.clone();
    policy.request_sealed_creation(None).await?;
    denied(&policy, &project, Refusal::Unconfirmed).await?;
    test_support::await_managed_quiescence(&policy).await?;
    ensure!(MemoryStore::seal_status(&plain.data_dir, &plain.project_scope)? == SealStatus::Absent);
    ensure!(!plain.data_dir.join("sealing").try_exists()?);
    let original = MemoryStore::open(plain.clone()).await?;
    original.put("original", &json!(123)).await?;
    original.close().await?;
    policy
        .request_sealed_creation(Some(Box::new(|_, _| panic!("unwanted enrollment"))))
        .await?;
    let live = open(&policy, &project).await?;
    let mut supplied = plain.clone();
    supplied.recover_with(other_key())?;
    denied(&supplied, &project, Refusal::NotSealed).await?;
    ensure!(live.get("original").await? == Some(json!(123)));
    live.close().await?;
    test_support::await_managed_quiescence(&policy).await?;
    ensure!(MemoryStore::seal_status(&plain.data_dir, &plain.project_scope)? == SealStatus::Plain);
    ensure!(!plain.data_dir.join("sealing").try_exists()?);
    Ok(())
}

#[tokio::test]
async fn recovered_owner_rechecks_live_attachments_and_keeps_the_surviving_client() -> Result<()> {
    kuru_memory::test_support::closing(async {
        test_support::warm_runtime_cache().await?;
        let root = test_support::tempdir()?;
        let result = tokio::time::timeout(
            test_support::fixture_deadline(2, 5),
            Box::pin(restart(root.path())),
        )
        .await?;
        root.release(result)
    })
    .await
}

async fn restart(path: &Path) -> Result<()> {
    let (project, mut target) = fixture(path).await?;
    let mut source = target.clone();
    source.data_dir = path.join("source");
    let key = crate::sealing::tests::provision(&mut source).await?;
    let backup = path.join("backup");
    let cancel = BackupCancellation::default();
    let memory = MemoryStore::open(source).await?;
    memory.put("entry", &json!("recovered-words")).await?;
    memory.backup(&project, &backup, &cancel).await?;
    memory.close().await?;
    let mut wrong = target.clone();
    wrong.recover_with(other_key())?;
    target.recover_with(key.to_string())?;
    MemoryStore::restore_backup(target.clone(), &project, &backup, false, &cancel).await?;
    ensure!(!target.data_dir.join("sealing").try_exists()?);

    // Cancel a real elected child before sending any input. No handshake or
    // database startup can occur even though the project already exists.
    let mut child = ServiceProcess::new(
        spawn_service(
            &target,
            &project,
            &crate::store::test_supervisor()?,
            None,
            Some(Uuid::new_v4()),
        )
        .await?,
    );
    drop(child.input.take());
    loop {
        if let Some(status) = child.try_wait()? {
            ensure!(!status.success());
            break;
        }
        tokio::time::sleep(super::super::READINESS_POLL_INTERVAL).await;
    }
    ensure!(EndpointRecord::read(&target.data_dir, &target.project_scope)?.is_none());
    denied(&wrong, &project, Refusal::Wrong).await?;
    test_support::await_managed_quiescence(&target).await?;
    let first = open(&target, &project).await?;
    let live = first.store_instance(&target.project_scope)?.to_owned();
    let mismatch = crate::server::check_recovery(&target, &Uuid::new_v4().to_string())
        .await
        .unwrap_err();
    ensure!(mismatch.downcast_ref::<Refusal>() == Some(&Refusal::Changed));
    denied(&wrong, &project, Refusal::Wrong).await?;
    wrong.read_only = true;
    denied(&wrong, &project, Refusal::Wrong).await?;
    let peer = open(&target, &project).await?;
    ensure!(peer.store_instance(&target.project_scope)? == live);
    first.close().await?;
    ensure!(peer.get("entry").await? == Some(json!("recovered-words")));
    peer.close().await?;
    test_support::await_managed_quiescence(&target).await?;
    ensure!(!target.data_dir.join("sealing").try_exists()?);
    let (seen, hits) = test_support::engine_contract::scan(
        path,
        &test_support::engine_contract::needles("recovery", &key),
    )?;
    ensure!(!seen.is_empty() && hits.is_empty());
    Ok(())
}
