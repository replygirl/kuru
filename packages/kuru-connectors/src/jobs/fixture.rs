//! Test-only connection held by a child in the owned shell tree.

use anyhow::{Context, Result, ensure};

pub fn child() -> Result<()> {
    use std::io::{Read, Write};
    let port = std::env::var("KURU_SHELL_CHILD_PORT")?.parse::<u16>()?;
    let mut socket = std::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))?;
    socket.set_read_timeout(Some(crate::IO_TIMEOUT))?;
    socket.write_all(b"r")?;
    let mut byte = [0u8; 1];
    let _ = socket.read(&mut byte)?;
    Ok(())
}

pub fn command(port: u16, test: &str) -> Result<String> {
    let binary = std::env::current_exe()?;
    let exe = binary.to_str().context("test binary is not UTF-8")?;
    ensure!(
        test.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'_')),
        "invalid child test name"
    );
    let args = format!("--exact {test} --ignored --nocapture");
    let profile = std::env::var("LLVM_PROFILE_FILE").ok();
    #[cfg(unix)]
    {
        let quote = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
        let env = profile
            .as_deref()
            .map(|s| format!("LLVM_PROFILE_FILE={} ", quote(s)))
            .unwrap_or_default();
        Ok(format!(
            "{env}KURU_SHELL_CHILD_PORT={port} {} {args}; exit $?",
            quote(exe)
        ))
    }
    #[cfg(windows)]
    {
        let quote = |s: &str| format!("'{}'", s.replace('\'', "''"));
        let env = profile
            .as_deref()
            .map(|s| format!("$env:LLVM_PROFILE_FILE={}; ", quote(s)))
            .unwrap_or_default();
        Ok(format!(
            "{env}$env:KURU_SHELL_CHILD_PORT='{port}'; & {} {args}; exit $LASTEXITCODE",
            quote(exe)
        ))
    }
}
