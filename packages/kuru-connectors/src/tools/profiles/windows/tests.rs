use super::*;
use kuru_core::{Config, ShellProfile};
use kuru_platform::fs::DirectoryExclusion;
use std::fs;

fn frame(op: u8, path: &[u8], size: u32) -> Vec<u8> {
    let mut data = vec![op];
    data.extend((path.len() as u32).to_le_bytes());
    data.extend(path);
    data.extend(size.to_le_bytes());
    data
}

#[tokio::test]
async fn file_frames_are_bounded_before_allocation_or_mutation() -> Result<()> {
    let mut input: &[u8] = &[];
    assert!(request(&mut input).await?.is_none());
    for bytes in [
        vec![0],
        vec![9],
        vec![1, 1, 128, 0, 0],
        vec![1, 1, 0, 0, 0],
        frame(2, b"", 0),
        frame(2, &[255], 0),
        frame(3, b"path", 1),
        frame(4, b"path", 1),
        frame(5, b"path", 1048577),
        frame(7, b"path", u32::MAX),
    ] {
        assert!(request(&mut bytes.as_slice()).await.is_err(), "{bytes:?}");
    }
    let mut bytes = frame(6, b"a b", 3);
    bytes.extend(b"a\0b");
    bytes.extend(frame(1, b".", 0));
    let mut remaining = bytes.as_slice();
    assert_eq!(
        request(&mut remaining).await?,
        Some((6, "a b".into(), b"a\0b".to_vec()))
    );
    assert_eq!(
        request(&mut remaining).await?,
        Some((1, ".".into(), vec![]))
    );
    assert!(request(&mut remaining).await?.is_none());
    Ok(())
}

#[tokio::test]
async fn command_release_requires_readiness_and_a_final_authority_check() -> Result<()> {
    let mut sent = Vec::new();
    let large = "s".repeat(MAX_DATA + 1);
    for (mut ready, text) in [(&[][..], "x"), (&[0][..], "x"), (&[1][..], large.as_str())] {
        let failure = send_source(&mut ready, &mut sent, text, None, || Ok(()))
            .await
            .unwrap_err();
        assert!(failure.is::<SetupRefused>() && sent.is_empty());
    }
    let mut calls = 0;
    send_source(&mut &[1][..], &mut sent, "x", None, || {
        calls += 1;
        ensure!(calls < 2, "reservation lost");
        Ok(())
    })
    .await
    .unwrap_err();
    assert_eq!(sent, [1, 0, 0, 0, b'x']);
    sent.clear();
    send_source(&mut &[1][..], &mut sent, "x", None, || Ok(())).await?;
    assert_eq!(sent, [1, 0, 0, 0, b'x', 1]);

    // A short write before release is safe to retry. Once the worker tries
    // the final byte, a transport error alone cannot prove non-execution.
    for (space, refused) in [(2, true), (4, true), (5, false)] {
        let mut output = [0u8; 5];
        let error = send_source(
            &mut &[1][..],
            &mut std::io::Cursor::new(&mut output[..space]),
            "x",
            None,
            || Ok(()),
        )
        .await
        .unwrap_err();
        assert_eq!(error.is::<SetupRefused>(), refused);
    }
    Ok(())
}

async fn capture(host: &ToolHost) -> Result<Boundary> {
    use crate::permissions::PermissionInvocation;
    use kuru_core::{NativeTool, PermissionSelector};
    let args = serde_json::json!({"command":"pwd"});
    let request =
        PermissionInvocation::new(PermissionSelector::native(NativeTool::Shell), None, &args)?;
    let (_, selected) = host
        .permission_service()
        .authorize_dispatch(&request, None)
        .await?;
    let mut boundary = Boundary::checked(host, selected.context("missing shell profile")?)?;
    boundary.reserve()?;
    boundary.files.ready()?;
    Ok(boundary)
}

#[tokio::test]
async fn live_files_check_raw_requests_aliases_and_configuration_for_every_root() -> Result<()> {
    let base = tempfile::tempdir()?;
    let root = base.path().join("project");
    let extra = base.path().join("extra");
    let state = extra.join("original");
    let config = extra.join("settings");
    for dir in [
        root.join("nested"),
        state.join("users/second"),
        config.clone(),
    ] {
        fs::create_dir_all(dir)?;
    }
    fs::write(config.join("prompt"), "keep")?;
    fs::write(state.join("login"), "private")?;
    fs::hard_link(state.join("login"), root.join("public"))?;
    fs::write(root.join("ordinary"), "old")?;
    fs::write(root.join("AGENTS.md"), "guide")?;
    let mut policy = Config {
        allow_shell: true,
        ..Default::default()
    };
    policy.shell.profile = ShellProfile::WorkspaceWrite;
    policy.shell.writable_directories.push(extra.join(""));
    let host = ToolHost::new(&root, &policy)?
        .with_directory_exclusion(Arc::new(DirectoryExclusion::covering(
            &state.join("users/second"),
            &state,
        )?))?
        .protect_user_config(Some(&config))?;
    let mut boundary = capture(&host).await?;
    let api = &boundary.files;
    let primary = api.workspace();
    let temp = PathBuf::from(api.temp().context("missing temporary area")?);
    let sub = |dir: &Path, leaf: &str| dir.join(leaf).to_str().unwrap().to_owned();
    let entry = |leaf: &str| sub(Path::new(primary), leaf);
    assert_eq!(api.apply(3, &entry("AGENTS.md"), b"")?, b"guide");
    assert_eq!(api.apply(3, &entry("ordinary"), b"")?, b"old");
    api.apply(1, &entry("nested\\"), &[])?;
    api.apply(2, &format!("{primary}\\"), &[])?;
    for op in [1, 3, 4, 5, 6, 8] {
        assert!(api.apply(op, &entry("ordinary\\"), &[]).is_err());
    }
    assert!(api.apply(4, &entry("AGENTS.md"), b"bad").is_err());
    assert!(api.apply(4, &sub(&config, "prompt"), b"bad").is_err());
    for path in [
        sub(&state, "login"),
        sub(&state, "users\\second\\new"),
        sub(&extra, ".Kuru\\outer"),
        sub(&extra, ".git"),
        sub(base.path(), "outside"),
        format!("{primary}2\\wrong"),
        entry("public"),
        entry(".enV.dev"),
        entry("nested\\.GIT"),
        entry("nested\\.ssh"),
        entry("kuru-shell-other"),
        entry("kuru-service-other"),
        entry("..\\outside"),
        entry("ordinary:stream"),
        entry("ordinary."),
        entry("CON"),
        entry("ordinary "),
        r"\\server\share".into(),
        r"\\.\pipe\foreign".into(),
    ] {
        for op in 1..=8 {
            assert!(api.apply(op, &path, &[]).is_err(), "{op}: {path}");
        }
    }
    assert_eq!(fs::read(state.join("login"))?, b"private");
    assert_eq!(fs::read(config.join("prompt"))?, b"keep");
    let ordinary = entry("ordinary");
    let cancel = || Err(anyhow::anyhow!("cancelled"));
    for op in [4, 5, 8] {
        assert!(api.checked(op, &ordinary, &[], cancel).is_err());
    }
    for op in [6, 7] {
        assert!(api.checked(op, &entry("never"), &[], cancel).is_err());
    }
    assert!(!root.join("never").exists());
    let checks = std::cell::Cell::new(0);
    let stop_during_list = || {
        checks.set(checks.get() + 1);
        ensure!(checks.get() < 3, "cancelled");
        Ok(())
    };
    assert!(api.checked(2, primary, &[], stop_during_list).is_err());
    assert_eq!(checks.get(), 3);
    assert!(api.apply(6, &ordinary, b"replace").is_err());
    assert!(api.apply(4, &ordinary, &vec![1; MAX_DATA + 1]).is_err());
    assert_eq!(fs::read(&ordinary)?, b"old");
    api.apply(4, &ordinary, b"v")?;
    api.apply(5, &ordinary, b"2")?;
    assert_eq!(fs::read(&ordinary)?, b"v2");
    api.apply(6, &sub(&extra, "new"), b"cache")?;
    assert_eq!(fs::read(extra.join("new"))?, b"cache");
    api.apply(7, &sub(&temp, "child"), &[])?;
    api.apply(4, &sub(&temp, "child\\file"), b"s")?;
    assert!(api.apply(4, &sub(&temp, "child\\.env"), b"s").is_err());
    api.apply(8, &ordinary, &[])?;
    assert!(!Path::new(&ordinary).try_exists()?);
    let list = api.apply(2, primary, &[])?;
    let listed: Vec<serde_json::Value> = serde_json::from_slice(&list)?;
    assert!(
        listed
            .iter()
            .any(|entry| entry["Name"] == "nested" && entry["PSIsContainer"] == true)
    );
    assert!(!listed.iter().any(|entry| entry["Name"] == "public"));
    boundary.release()?;
    assert!(!temp.try_exists()?);
    host.permission_service()
        .set_shell_profile(ShellProfile::ReadOnly)?;
    let readonly = capture(&host).await?;
    let root = readonly.files.workspace();
    assert!(readonly.files.temp().is_none());
    for code in 4..=8 {
        assert!(
            readonly
                .files
                .apply(code, &format!("{root}\\new"), &[])
                .is_err()
        );
    }
    assert!(readonly.files.apply(3, &sub(&extra, "new"), &[]).is_err());
    Ok(())
}
