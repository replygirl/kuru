use super::*;

const KEY: &str = "f3a400dff3614031bfc04426de50b00b";

#[test]
fn scheduler_rejects_paths_controls_and_key_injection() {
    for key in ["", "kuru", &"g".repeat(32), &"f".repeat(33), "../data"] {
        assert!(Wakeup::new(key).is_err());
    }
    assert!(Launch::checked(Path::new("relative"), &[]).is_err());
    let absolute = std::env::current_exe().unwrap();
    let argument = |text: &str| Launch::checked(&absolute, &[text.to_owned()]);
    assert!(argument("no\0more").is_err());
    assert!(argument("next\nLaunch").is_err());
    assert!(argument("a\tb").is_err());
    assert!(argument("\u{ffff}").is_err());
    assert_eq!(argument("%HOME%").is_err(), cfg!(windows));
    assert_eq!(argument(";").is_err(), cfg!(target_os = "linux"));
    assert!(argument("ordinary $USER and spaces").is_ok());
}

#[test]
fn job_definitions_keep_arguments_literal_and_wake_without_personal_data() {
    let Wakeup(key) = Wakeup::new(KEY).unwrap();
    let program = "/absolute/Kuru & Co";
    let sample = Launch {
        program: program.into(),
        args: vec!["$USER".into(), "%n".into(), "<🐱>\"".into(), "\\".into()],
    };
    let plist = agent(&key, &sample);
    assert!(plist.contains("<key>StartCalendarInterval</key><dict/>"));
    assert!(plist.contains("<string>/absolute/Kuru &amp; Co</string><string>$USER</string><string>%n</string><string>&lt;🐱&gt;\"</string>"));
    let unit = service(&sample);
    assert!(unit.contains(r#"ExecStart=:"/absolute/Kuru & Co" "$USER" "%%n" "<🐱>\"" "\\""#));
    assert!(TIMER.contains("OnCalendar=*-*-* *:*:00") && TIMER.contains("Persistent=true"));
    let bytes = task("S-1-5-123", r"C:\A & B\app.exe", "\"<🐱>\"");
    assert!(bytes.starts_with(&[0xff, 0xfe]));
    let units = bytes[2..]
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .collect::<Vec<_>>();
    let xml = String::from_utf16(&units).unwrap();
    for exact in [
        "<Interval>PT1M</Interval>",
        "<UserId>S-1-5-123</UserId>",
        "<LogonType>InteractiveToken</LogonType>",
        "<RunLevel>LeastPrivilege</RunLevel>",
        "<StartWhenAvailable>true</StartWhenAvailable>",
        "<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>",
        r#"<Command>C:\A &amp; B\app.exe</Command><Arguments>"&lt;🐱&gt;"</Arguments>"#,
    ] {
        assert!(xml.contains(exact), "{exact}");
    }
}

pub(super) fn hosted() -> bool {
    std::env::var_os("GITHUB_ACTIONS").as_deref() == Some(std::ffi::OsStr::new("true"))
        && std::env::var_os("RUNNER_ENVIRONMENT").as_deref()
            == Some(std::ffi::OsStr::new("github-hosted"))
}

async fn present(key: Wakeup) -> io::Result<bool> {
    #[cfg(unix)]
    {
        tokio::task::spawn_blocking(move || unix::present(key)).await?
    }
    #[cfg(windows)]
    {
        windows::present(&key).await
    }
}

#[tokio::test]
async fn hosted_native_scheduler_installs_and_removes_an_inert_task() -> io::Result<()> {
    if !hosted() {
        return Ok(());
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let wake = Wakeup::new(&format!("{:08x}{nanos:024x}", std::process::id()))?;
    let temp = tempfile::tempdir()?;
    let private = crate::fs::Directory::ensure_private(&temp.path().join("scheduler"))?;
    #[cfg(unix)]
    let target = (std::path::PathBuf::from("/usr/bin/true"), vec![]);
    #[cfg(windows)]
    let target = (
        crate::windows::process::system_directory()?.join("where.exe"),
        vec!["/?".into()],
    );
    wake.install(&target.0, &target.1, private.path()).await?;
    let installed = present(wake.clone()).await;
    wake.remove().await?;
    assert!(installed?, "the native scheduler lost the new entry");
    assert!(
        !present(wake).await?,
        "the native scheduler kept the entry after removal"
    );
    assert!(std::fs::read_dir(private.path())?.next().is_none());
    Ok(())
}
