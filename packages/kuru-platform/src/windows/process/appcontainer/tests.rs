//! Compare genuine launch evidence with evidence for the wrong authority.
//! Every process is owned by this test. The test never acts on a numeric ID.
use super::*;
use crate::windows::process::{
    Console, NativeChild, NativeSpawnSpec, Stdio, create_job, image_name, job_accounting,
    job_process_ids, open_member, process_object_retained, process_stamp, system_directory,
};
use std::time::Duration;

fn expected(sid: &str, internet: bool) -> io::Result<Launch> {
    Identity {
        sid: sid.into(),
        internet,
    }
    .prepare()
}

#[track_caller]
fn refused(check: io::Result<()>, reason: &str) {
    let error = check.unwrap_err();
    assert!(
        error.to_string().contains(reason),
        "expected {reason:?}, got {error}"
    );
}

// Keep a fixed inbox process waiting for input on a private pipe. Its
// retained process and Job handles outlive all the negative observations.
async fn start(package: Option<(Identity, &BootstrapStorage)>) -> io::Result<NativeChild> {
    let system = system_directory()?;
    let mut spec = NativeSpawnSpec::new(system.join("cmd.exe"), system);
    spec.args = vec!["/d".into(), "/q".into()];
    spec.console = Console::PrivateHidden;
    spec.stdin = Stdio::Pipe;
    if let Some((identity, storage)) = package {
        // Windows resolves the new package storage relative to this path.
        spec.environment.push((
            "LOCALAPPDATA".into(),
            storage.local_app_data()?.as_os_str().into(),
        ));
        spec.appcontainer = Some(identity);
    }
    for key in ["SystemRoot", "SystemDrive", "WINDIR", "LLVM_PROFILE_FILE"] {
        if let Some(value) = std::env::var_os(key) {
            spec.environment.push((key.into(), value));
        }
    }
    spec.spawn()
        .await
        .map_err(|error| io::Error::other(format!("control launch failed: {error}")))
}

async fn finish(mut child: NativeChild) -> io::Result<()> {
    assert!(child.try_wait()?.is_none(), "control exited before release");
    child.terminate()?;
    child.wait(Duration::from_secs(10)).await?;
    assert_eq!(
        job_accounting(child.job.as_ref().unwrap())?.ActiveProcesses,
        0
    );
    Ok(())
}

#[tokio::test]
async fn job_membership_and_a_live_pid_do_not_prove_isolation() -> io::Result<()> {
    let child = start(None).await?;
    let job = child.job.as_ref().unwrap();
    let unrelated = create_job(false)?;
    let stamp = process_stamp(&child.process)?;
    let member = open_member(job, child.id())?;
    assert_eq!(process_stamp(&member)?, stamp);
    assert!(process_object_retained(stamp)?);

    // An empty Job and a non-Job handle cannot vouch for a live child.
    assert!(open_member(&unrelated, child.id()).is_err());
    assert!(open_member(&child.process, child.id()).is_err());
    assert!(open_member(job, 0).is_err());
    assert!(!process_object_retained(
        crate::windows::process::ProcessStamp { id: 0, ..stamp }
    )?);
    assert!(job_accounting(&child.process).is_err());
    assert!(job_process_ids(&child.process).is_err());
    assert!(image_name(&member, &mut [0]).is_err());
    assert!(
        image_name(&member, &mut [0; 32768])?
            .to_string_lossy()
            .to_ascii_lowercase()
            .ends_with(r"\cmd.exe")
    );

    // No package identity should be accepted for an ordinary command.
    let check = expected("S-1-15-2-1", false)?;
    refused(check.verify(&child.process, None), "needs an owned Job");
    refused(
        check.verify(&child.process, Some(&unrelated)),
        "did not enter the owned Job",
    );
    refused(
        check.verify(&child.process, Some(job)),
        "no AppContainer token",
    );
    assert!(verify_access(&child.process, &check.identity.sid).is_err());
    finish(child).await
}

#[tokio::test]
async fn package_and_enabled_capabilities_must_match_the_launch() -> io::Result<()> {
    let mut storage = None;
    let (identity, profile) = Identity::create(true, &mut storage)?;
    let sid = identity.sid.clone();
    let child = start(Some((identity, profile))).await?;
    {
        let check = |expected: &Launch| expected.verify(&child.process, child.job.as_ref());
        check(&expected(&sid, true)?)?;
        let wrong_package = expected("S-1-15-2-1", true)?;
        refused(check(&wrong_package), "package identity");
        let offline = expected(&sid, false)?;
        refused(check(&offline), "number of process capabilities");

        // Check the effective package grant separately from the token SID.
        // Vary only the verifier, never the child's access or system policy.
        let mut verifier = expected(&sid, true)?;
        verifier.identity.sid = wrong_package.identity.sid;
        refused(check(&verifier), "package access control failed");
        verifier.identity.sid = "invalid".into();
        refused(check(&verifier), "package access:");
        verifier.identity.sid = sid;
        // A different capability with the same count must also fail.
        let original = std::mem::replace(
            verifier.capabilities.last_mut().unwrap(),
            parse_sid("S-1-15-3-2")?,
        );
        refused(check(&verifier), "missing requested process capability");
        *verifier.capabilities.last_mut().unwrap() = original;
        check(&verifier)?;
    }
    finish(child).await?;
    storage.unwrap().retire()
}

#[test]
fn registration_and_retirement_require_positive_evidence() -> io::Result<()> {
    assert!(expected("bad sid", false).is_err());
    assert!(hresult("registration", 1).is_err());
    let mut owner = None;
    Identity::create(false, &mut owner)?;
    let mut storage = owner.unwrap();
    storage.retire()?;
    // Simulate a path still present after retirement using only a throwaway
    // test directory. Never recreate a Windows-managed package path.
    let other = tempfile::tempdir()?;
    let marker = other.path().join("unrelated");
    std::fs::write(&marker, "original")?;
    storage.root = Some(other.path().to_owned());
    assert!(storage.local_app_data().is_err());
    assert!(storage.retire().is_err());
    assert_eq!(std::fs::read(marker)?, b"original");
    other.close()?;
    storage.retire()
}
