#![cfg(test)]
#![cfg(windows)]

#[path = "../../../packages/kuru-delivery/tests/support/mise_acceptance.rs"]
mod acceptance;

#[tokio::test]
async fn native_mise_github_backend_installs_and_activates_real_offline_kuru() {
    let explicit = std::env::var_os("KURU_EMBEDDED_TEST_BINARY").map(std::path::PathBuf::from);
    let cargo = std::path::Path::new(env!("CARGO_BIN_EXE_kuru"));
    acceptance::run(cargo, explicit.as_deref()).await.unwrap();
}

#[test]
fn native_mise_cleanup_rechecks_a_sharing_violation_after_purge() -> anyhow::Result<()> {
    use std::{fs, os::windows::fs::OpenOptionsExt, time::Duration};

    for released in [true, false] {
        let root = tempfile::tempdir()?;
        let path = root.path().to_owned();
        let mut hold = Some(
            fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .share_mode(0)
                .open(path.join("held"))?,
        );
        let budget = if released {
            Duration::from_secs(2)
        } else {
            Duration::ZERO
        };
        let result = acceptance::remove_retired_root(root, budget, |_| drop(hold.take()));
        if released {
            result?;
            assert!(hold.is_none());
            assert!(!path.try_exists()?);
        } else {
            let error = result.unwrap_err();
            drop(hold);
            assert!(path.join("held").try_exists()?);
            fs::remove_dir_all(&path)?;
            assert_eq!(
                error
                    .downcast_ref::<std::io::Error>()
                    .and_then(std::io::Error::raw_os_error),
                Some(32)
            );
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires an exact staged Windows release candidate"]
async fn native_mise_installs_and_activates_exact_staged_windows_archive() {
    let archive = std::env::var_os("KURU_STAGED_WINDOWS_ARCHIVE")
        .map(std::path::PathBuf::from)
        .expect("KURU_STAGED_WINDOWS_ARCHIVE is required");
    acceptance::run_staged(&archive).await.unwrap();
}
