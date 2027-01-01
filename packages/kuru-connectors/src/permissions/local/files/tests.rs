use super::*;
use axum::{Router, response::Redirect, routing::get};
use tokio::{net::TcpListener, sync::Notify, time::timeout};

fn private() -> Result<(tempfile::TempDir, ModelFiles)> {
    let temp = tempfile::tempdir()?;
    let root = Directory::ensure_private(&temp.path().join("review"))?;
    let storage = ModelFiles::open(&root)?;
    Ok((temp, storage))
}

#[test]
fn model_origin_and_release_identity_are_pinned() {
    for asset in ASSETS {
        let url = Url::parse(asset.url).unwrap();
        assert!(distribution(&url));
        assert!(REVISION.contains(&asset.sha256[..8]));
        assert_eq!(asset.sha256.len(), 64);
        assert!(!url.path().contains("/main/"));
    }
    assert_eq!(DOWNLOAD_BYTES, 455843518);
    for invalid in [
        "http://huggingface.co/example",
        "https://bad-huggingface.co/file",
        "https://huggingface.co.invalid",
        "https://fake:pass@huggingface.co",
        "https://huggingface.co:8443",
        "https://127.0.0.1",
    ] {
        assert!(!distribution(&Url::parse(invalid).unwrap()));
    }
    assert!(distribution(
        &Url::parse("https://cas-bridge.xethub.hf.co/data").unwrap()
    ));
}

#[tokio::test]
async fn only_two_matching_assets_publish_and_cancel_never_replaces_a_good_model() -> Result<()> {
    timeout(Duration::from_secs(12), transfer_fixture()).await?
}

async fn transfer_fixture() -> Result<()> {
    let (_temp, files) = private()?;
    assert!(!files.installed()?);
    assert!(files.load().is_err());
    let reached = Arc::new(Notify::new());
    let signal = reached.clone();
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let base = format!("http://{}", listener.local_addr()?);
    let app = Router::new()
        .route("/weights", get(|| async { "weights" }))
        .route("/tokens", get(|| async { "tokens" }))
        .route("/other", get(|| async { "broken" }))
        .route(
            "/redirect",
            get(|| async { Redirect::temporary("http://localhost/forbidden") }),
        )
        .route(
            "/stall",
            get(move || async move {
                signal.notify_one();
                std::future::pending::<String>().await
            }),
        );
    let server = tokio::spawn(async move { axum::serve(listener, app).await });
    let weight_url = format!("{base}/weights");
    let token_url = format!("{base}/tokens");
    let first = hex_digest(&Sha256::digest(b"weights"));
    let second = hex_digest(&Sha256::digest(b"tokens"));
    let mut assets = [
        Asset {
            url: &weight_url,
            len: 7,
            sha256: &first,
        },
        Asset {
            url: &token_url,
            len: 6,
            sha256: &second,
        },
    ];
    let count = std::sync::atomic::AtomicU64::new(0);
    files
        .transfer(&assets, |n| {
            count.store(n, std::sync::atomic::Ordering::Relaxed)
        })
        .await?;
    assert_eq!(count.into_inner(), 13);
    let (identity, bytes) = files.verified_bytes(&assets)?;
    assert_eq!(bytes, b"weightstokens");
    assert_eq!(files.present()?, Some(identity));
    assert!(!files.installed()?);
    let original = files.0.file_info(OsStr::new(REVISION))?.identity;
    for route in ["other", "redirect", "weights", "missing"] {
        let url = format!("{base}/{route}");
        let bad = [
            assets[0],
            Asset {
                url: &url,
                ..assets[1]
            },
        ];
        assert!(files.transfer(&bad, |_| {}).await.is_err());
        assert!(files.open_file(STAGE)?.is_none());
        assert_eq!(files.0.file_info(OsStr::new(REVISION))?.identity, original);
    }
    let stall = format!("{base}/stall");
    assets[1].url = &stall;
    {
        let mut waiting = Box::pin(files.transfer(&assets, |_| {}));
        tokio::select! {
            _=reached.notified()=>{},
            _=&mut waiting=>anyhow::bail!("unexpected download completion"),
        }
        assert!(files.remove().is_err());
    }
    server.abort();
    let _ = server.await;
    assert!(files.open_file(STAGE)?.is_none());
    assert_eq!(files.verified_bytes(&assets)?, (identity, bytes));
    assert!(verify(b"wrong__tokens", &assets).is_err());
    assert!(verify(b"weightstoken", &assets).is_err());
    files.remove()?;
    files.remove()?;
    assert!(files.open_file(REVISION)?.is_none());
    Ok(())
}

#[cfg(unix)]
#[test]
fn model_files_reject_link_aliases_without_touching_other_data() -> Result<()> {
    use std::{io::Write, os::unix::fs::symlink};
    let (temp, files) = private()?;
    let outside = temp.path().join("original");
    let mut f = File::create(&outside)?;
    f.write_all(b"unrelated")?;
    symlink(&outside, files.0.path().join(REVISION))?;
    assert!(files.installed().is_err());
    assert!(files.remove().is_err());
    std::fs::hard_link(&outside, files.0.path().join(STAGE))?;
    assert!(files.discard(STAGE).is_err());
    assert_eq!(std::fs::read(&outside)?, b"unrelated");
    Ok(())
}
