#![forbid(unsafe_code)]

//! A native wire peer for connector integration tests. The owning tests supply
//! ordered I/O steps and validate captured requests with serde_json. This
//! process deliberately uses only std so it can be compiled once by rustc,
//! without recursive Cargo invocations or an external interpreter.

use std::{
    fs::{self, File},
    io::{self, BufRead, Read, Write},
    path::{Path, PathBuf},
    process, thread,
    time::{Duration, Instant},
};

fn main() -> io::Result<()> {
    let mut arguments = std::env::args_os();
    let invocation = arguments.next();
    if arguments
        .next()
        .is_some_and(|value| value == "--hold-stderr")
    {
        let milliseconds = arguments
            .next()
            .and_then(|value| value.into_string().ok())
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| io::Error::other("missing hold duration"))?;
        thread::sleep(Duration::from_millis(milliseconds));
        return Ok(());
    }
    // The harness supplies an absolute argv[0] for the fixture's own plan.
    // Executable discovery describes shared code, not this invocation's data.
    let executable = PathBuf::from(invocation.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "missing fixture invocation path",
        )
    })?);
    if !executable.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "fixture invocation path must be absolute",
        ));
    }
    let result = run(&executable);
    if let (Err(error), Some(directory)) = (&result, executable.parent()) {
        // Keep unexpected fixture failures beside its transcript so the
        // owning test can distinguish them from deliberate stderr steps.
        let _ = fs::write(
            directory.join(format!("{}.error", process::id())),
            error.to_string(),
        );
    }
    result
}

fn run(executable: &Path) -> io::Result<()> {
    let directory = executable
        .parent()
        .ok_or_else(|| io::Error::other("fixture directory"))?;
    fs::write(
        directory.join(format!("{}.started", process::id())),
        format!(
            "invocation={executable:?}\ncurrent_exe={:?}\n",
            std::env::current_exe()
        ),
    )?;
    fs::write(
        directory.join(format!("{}.environment", process::id())),
        format!(
            "inherited={}\noverride={}\n",
            std::env::var_os("KURU_MCP_INHERITED_SENTINEL").is_some(),
            std::env::var_os("KURU_MCP_CONFIGURED_SENTINEL")
                .is_some_and(|value| value == "configured")
        ),
    )?;
    let plan_path = executable.with_extension("plan");
    let plan = fs::read_to_string(&plan_path).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("read fixture plan {}: {error}", plan_path.display()),
        )
    })?;
    let mut transcript = File::create(directory.join(format!("{}.requests", process::id())))?;
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let stdout = io::stdout();
    let mut output = stdout.lock();
    let stderr = io::stderr();
    let mut errors = stderr.lock();
    for step in plan.lines() {
        let (operation, argument) = step.split_once(' ').unwrap_or((step, ""));
        match operation {
            "legacy-probe" => {
                let mut line = String::new();
                if input.read_line(&mut line)? == 0 {
                    return Err(io::Error::other("missing MCP discovery probe"));
                }
                fs::write(directory.join(format!("{}.probes", process::id())), line)?;
                output.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":0,\"error\":{\"code\":-32602,\"message\":\"Initialize first\"}}\n")?;
                output.flush()?;
            }
            "exit-on-probe" => {
                let mut line = String::new();
                input.read_line(&mut line)?;
                if line.contains("server/discover") {
                    fs::write(directory.join(format!("{}.probes", process::id())), line)?;
                    writeln!(errors, "expected initialize")?;
                    return Ok(());
                }
                transcript.write_all(line.as_bytes())?;
                transcript.flush()?;
            }
            "read-language" => {
                let mut header = String::new();
                input.read_line(&mut header)?;
                let length = header
                    .trim_end()
                    .strip_prefix("Content-Length: ")
                    .and_then(|n| n.parse::<usize>().ok())
                    .filter(|n| *n <= 2 * 1024 * 1024)
                    .ok_or_else(|| io::Error::other("missing language frame length"))?;
                input.read_line(&mut header)?;
                if !header.ends_with("\r\n\r\n") {
                    return Err(io::Error::other("invalid language frame delimiter"));
                }
                let mut body = vec![0; length];
                input.read_exact(&mut body)?;
                transcript.write_all(&body)?;
                transcript.write_all(b"\n")?;
                transcript.flush()?;
            }
            "write-language" => {
                write!(
                    output,
                    "Content-Length: {}\r\n\r\n{argument}",
                    argument.len()
                )?;
                output.flush()?;
            }
            "read" | "eof" => {
                let mut line = String::new();
                let count = input.read_line(&mut line)?;
                if count > 0 {
                    transcript.write_all(line.as_bytes())?;
                    transcript.flush()?;
                }
                if (count == 0) != (operation == "eof") {
                    return Err(io::Error::other(format!(
                        "unexpected input during {operation}"
                    )));
                }
            }
            "write" => {
                writeln!(output, "{argument}")?;
                output.flush()?;
            }
            "repeat" => {
                let count = argument.parse::<usize>().map_err(io::Error::other)?;
                output.write_all(&vec![b'x'; count])?;
                output.write_all(b"\n")?;
                output.flush()?;
            }
            "stderr" => {
                writeln!(errors, "{argument}")?;
                errors.flush()?;
            }
            "stderr-repeat" => {
                let count = argument.parse::<usize>().map_err(io::Error::other)?;
                errors.write_all(&vec![b'x'; count])?;
                errors.write_all(b"\n")?;
                errors.flush()?;
            }
            "stderr-invalid" => {
                errors.write_all(&[0xff])?;
                errors.flush()?;
            }
            "hold-stderr" => {
                let milliseconds = argument.parse::<u64>().map_err(io::Error::other)?;
                process::Command::new(std::env::current_exe()?)
                    .arg("--hold-stderr")
                    .arg(milliseconds.to_string())
                    .stdin(process::Stdio::null())
                    .stdout(process::Stdio::null())
                    .spawn()?;
            }
            "sleep" => {
                thread::sleep(Duration::from_millis(
                    argument.parse().map_err(io::Error::other)?,
                ));
            }
            "park" => {
                // Hold until the product closes stdin. Drained input is not
                // part of the transcript, so a parked peer records nothing.
                io::copy(&mut input, &mut io::sink())?;
            }
            "await-release" => {
                // The owning test creates this file once the peer may go on.
                // The interval is only the check cadence. The plan's bound is
                // the product's budget for the request this peer holds, so a
                // release after it serves nothing; the peer then fails rather
                // than outlive an owner that was killed before its cleanup.
                let (name, milliseconds) = argument
                    .split_once(' ')
                    .ok_or_else(|| io::Error::other("release name and bound"))?;
                let bound = Duration::from_millis(milliseconds.parse().map_err(io::Error::other)?);
                let deadline = Instant::now() + bound;
                let release = directory.join(format!("{name}.release"));
                while !release.try_exists()? {
                    if Instant::now() >= deadline {
                        return Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            format!("{name} was not released within {milliseconds} ms"),
                        ));
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            }
            other => {
                return Err(io::Error::other(format!(
                    "unknown fixture operation {other}"
                )));
            }
        }
    }
    fs::write(
        directory.join(format!("{}.done", process::id())),
        b"complete",
    )
}
