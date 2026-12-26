#[cfg(not(windows))]
#[tokio::main]
async fn main() -> anyhow::Result<std::process::ExitCode> {
    finish_dispatch(Box::pin(dispatch()).await)
}

#[cfg(windows)]
fn main() -> anyhow::Result<std::process::ExitCode> {
    const DISPATCH_STACK_BYTES: usize = 8 * 1024 * 1024;

    let worker = std::thread::Builder::new()
        .name("kuru-dispatch".into())
        .stack_size(DISPATCH_STACK_BYTES)
        .spawn(windows_dispatch)
        .map_err(|error| anyhow::anyhow!("start Kuru Windows dispatch worker: {error}"))?;
    let result = worker
        .join()
        .map_err(|_| anyhow::anyhow!("Kuru Windows dispatch worker panicked"))?;
    finish_dispatch(result)
}

#[cfg(windows)]
#[tokio::main]
async fn windows_dispatch() -> anyhow::Result<()> {
    Box::pin(dispatch()).await
}

fn finish_dispatch(result: anyhow::Result<()>) -> anyhow::Result<std::process::ExitCode> {
    if let Err(error) = &result
        && let Some(code) = kuru::cli::headless_exit_code(error)
            .or_else(|| kuru::cli::canary_exit_code(error))
            .or_else(|| kuru::cli::doctor_exit_code(error))
    {
        // All authority cleanup completed before the CLI returned this typed
        // status. Only a stdout/stdin-only OS thread may remain kernel-blocked.
        if let Some(report) = kuru::cli::headless_refusal_json(error) {
            eprintln!("{report}");
        } else {
            eprintln!("Error: {error:#}");
        }
        return Ok(std::process::ExitCode::from(u8::try_from(code)?));
    }
    result.map(|()| std::process::ExitCode::SUCCESS)
}

async fn dispatch() -> anyhow::Result<()> {
    #[cfg(feature = "test-support")]
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--internal-memory-key-fixture"))
    {
        return kuru_memory::test_support::installed_memory_key(std::env::args_os().skip(2)).await;
    }
    #[cfg(feature = "test-support")]
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new(
            "--internal-subscription-cleanup-fixture",
        ))
    {
        let mut arguments = std::env::args_os().skip(2);
        let (Some(data), Some(project), None) =
            (arguments.next(), arguments.next(), arguments.next())
        else {
            anyhow::bail!("invalid subscription fixture arguments")
        };
        return kuru_connectors::AuthManager::retire_test_subscription(data.into(), project.into())
            .await;
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--internal-exit-dream"))
    {
        return Box::pin(kuru::exit_dream::worker(std::env::args_os().nth(2))).await;
    }
    #[cfg(windows)]
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--internal-update-helper"))
    {
        return kuru_delivery::update::run_helper(std::env::args_os().skip(2).collect()).await;
    }
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--internal-dolt-supervisor"))
    {
        return kuru_memory::server::supervisor_entry().await;
    }
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--internal-memory-service"))
    {
        return kuru_memory::service::service_entry(std::env::args_os().skip(2)).await;
    }
    kuru::cli::run_with_diagnostics().await
}
