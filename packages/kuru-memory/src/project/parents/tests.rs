use super::*;
use crate as kuru_memory;
use crate::{MemorySchema, test_support};
use std::fs;

fn tree(project: &Path, data: &Path) -> Result<ParentDirectories> {
    Ok(ParentDirectories::for_test(
        Project::resolve(project)?,
        Arc::new(files::directory(data)?),
    ))
}

async fn options(project: &Path, data: &Path) -> Result<OpenOptions> {
    test_support::warmed_open_options(data.to_owned(), scope(project)).await
}

async fn create(options: &OpenOptions) -> Result<String> {
    let store = MemoryStore::open(options.clone()).await?;
    let before = store.status().await?;
    store.close().await?;
    Ok(before.revision)
}

#[tokio::test]
async fn discovery_skips_empty_directories_and_respects_private_boundaries() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let state = test_support::tempdir()?;
        let root = tempfile::tempdir()?;
        let grandparent = root.path().canonicalize()?;
        let middle = grandparent.join("middle");
        let child = middle.join("child");
        fs::create_dir_all(&child)?;
        let child = tree(&child, state.path())?;
        let parent = tree(&middle, state.path())?;
        let ancestor = options(&grandparent, state.path()).await?;
        create(&ancestor).await?;
        let discovered = child.discover().await?;
        assert_eq!(discovered.entries.len(), 1);
        assert_eq!(discovered.entries[0].directory(), grandparent);
        assert!(discovered.stop.is_none());
        assert!(!MemoryStore::exists(state.path(), &scope(&middle))?);

        parent.set_stop(true).await?;
        let stopped = Some(ParentStop {
            directory: middle.clone(),
            unreadable: false,
        });
        for session in [&child, &parent] {
            let list = session.discover().await?;
            assert_eq!(list.stop, stopped);
            assert!(list.entries.is_empty());
        }
        assert!(!MemoryStore::exists(state.path(), &scope(&middle))?);
        create(&options(&middle, state.path()).await?).await?;
        let list = child.discover().await?;
        assert_eq!(list.stop, stopped);
        assert_eq!(list.entries.len(), 1);
        assert_eq!(list.entries[0].directory(), middle);
        parent.set_stop(false).await?;
        let list = child.discover().await?;
        assert_eq!(list.entries.len(), 2);
        assert_eq!(list.entries[0].directory(), middle);
        assert_eq!(list.entries[1].directory(), grandparent);
        child.set_stop(true).await?;
        assert!(child.discover().await?.entries.is_empty());
        child.set_stop(false).await?;

        let choice = DirectoryChoice::load(&parent.data, &scope(&middle))?;
        let name = state.path().join(choice.name());
        for value in [
            br#"{"version":1,"scope":"different","stop_parents":false}"#.as_slice(),
            b"{",
        ] {
            files::write(&name, value)?;
            let list = child.discover().await?;
            assert_eq!(
                list.stop,
                Some(ParentStop {
                    directory: middle.clone(),
                    unreadable: true
                })
            );
            assert_eq!(list.entries.len(), 1);
            assert!(parent.set_stop(false).await.is_err());
            assert_eq!(fs::read(&name)?, value);
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn live_and_cold_probes_release_the_parent_and_refuse_a_replacement() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let state = test_support::tempdir()?;
        let root = tempfile::tempdir()?;
        let parent = root.path().canonicalize()?;
        let child = parent.join("child");
        fs::create_dir(&child)?;
        let options = options(&parent, state.path()).await?;
        let result = async {
            let tree = tree(&child, state.path())?;
            let (_, opening) = MemoryStore::open_managed_observed(
                options.clone(),
                parent,
                options.supervisor.clone().unwrap(),
            );
            let live = opening.await?;
            let before = live.status().await?;
            let selected = tree.discover().await?.entries.remove(0);
            assert_eq!(
                selected.instance(),
                Some(live.store_instance(selected.scope())?)
            );
            selected.inspect().await?;
            assert!(live.live_session_drivers().await?.is_empty());
            assert_eq!(live.status().await?.revision, before.revision);
            live.close().await?;
            test_support::await_managed_quiescence(&options).await?;

            let owner = test_support::hold_owner_lock(&options)?;
            assert_eq!(selected.inspect().await, Err(InspectionFailure::Busy));
            owner.release()?;
            let maintenance = crate::service::acquire_maintenance_permit(&options).await?;
            assert_eq!(selected.inspect().await, Err(InspectionFailure::Busy));
            drop(maintenance);
            let startup = store::hold_startup_lock(&options)?;
            let probe = selected.inspect().await;
            files::release_lock(startup);
            assert_eq!(probe, Err(InspectionFailure::Busy));
            selected.inspect().await?;
            assert_eq!(create(&options).await?, before.revision);

            fs::rename(&before.directory, state.path().join("original"))?;
            assert_eq!(selected.inspect().await, Err(InspectionFailure::Changed));
            assert!(!before.directory.exists());
            create(&options).await?;
            let replacement = tree.discover().await?.entries.remove(0);
            assert_ne!(selected.instance(), replacement.instance());
            assert_eq!(selected.inspect().await, Err(InspectionFailure::Changed));
            replacement.inspect().await?;
            Ok(())
        }
        .await;
        let quiet = test_support::await_managed_quiescence(&options).await;
        state.release(result.and(quiet))
    })
    .await
}

#[tokio::test]
async fn invalid_and_old_stores_are_listed_without_repair_or_upgrade() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let state = test_support::tempdir()?;
        let root = tempfile::tempdir()?;
        let current = root.path().canonicalize()?;
        let old = current.join("old");
        let damaged = old.join("damaged");
        let child = damaged.join("child");
        fs::create_dir_all(&child)?;
        let current = options(&current, state.path()).await?;
        let old = options(&old, state.path()).await?;
        let damaged = store::project_directory(state.path(), &scope(&damaged))?;
        create(&current).await?;
        store::released_v1(&old).await?;
        files::private_dir(&damaged)?;
        files::write(&damaged.join("ready.json"), b"{")?;
        let list = tree(&child, state.path())?.discover().await?;
        assert_eq!(list.entries.len(), 3);
        assert_eq!(
            list.entries[0].inspect().await,
            Err(InspectionFailure::Damaged)
        );
        let preserved = || async {
            let mut options = old.clone();
            options.read_only = true;
            options.expected_instance = list.entries[1].instance().map(str::to_owned);
            let reader = store::MemoryStore::open_preserved(options).await?;
            let before = reader.status().await?;
            reader.close().await?;
            Ok::<_, anyhow::Error>(before.revision)
        };
        let before = preserved().await?;
        assert!(matches!(
            list.entries[1].inspect().await,
            Err(InspectionFailure::NeedsUpgrade {
                schema: MemorySchema::Project,
                found: 1,
                ..
            })
        ));
        list.entries[2].inspect().await?;
        assert_eq!(preserved().await?, before);
        assert_eq!(fs::read(damaged.join("ready.json"))?, b"{");
        Ok(())
    })
    .await
}
