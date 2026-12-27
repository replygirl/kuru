//! Register a periodic invocation with the logged-in user's scheduler.
//! Only paths and public launch options belong in the job. The owner
//! checks its private state on every start, including late or duplicate ones.
use std::{io, path::Path, time::Duration};

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

/// One opaque registration key from the caller's private state. The caller
/// serializes changes, retains the key until removal, and never reuses it.
#[derive(Clone)]
pub struct Wakeup(String);

struct Launch {
    program: String,
    args: Vec<String>,
}

// Scheduler control utilities have null stdio, no interaction and no
// progress channel. Bound one response wait, never the task they install.
const CONTROL_WAIT: Duration = Duration::from_secs(30);

impl Wakeup {
    pub fn new(key: &str) -> io::Result<Self> {
        if key.len() != 32 || !key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(invalid("invalid scheduler key"));
        }
        Ok(Self(format!("io.kuru.wakeup.{key}")))
    }

    /// Install a new per-user calendar wake-up. Use a stable installed
    /// program path. Task Scheduler imports its XML from private storage.
    pub async fn install(&self, program: &Path, args: &[String], private: &Path) -> io::Result<()> {
        let launch = Launch::checked(program, args)?;
        #[cfg(unix)]
        {
            let _ = private;
            unix::update(self.clone(), Some(launch)).await
        }
        #[cfg(windows)]
        {
            windows::install(self, launch, private).await
        }
    }

    /// Disable the application policy first. An already started process
    /// can still be checking whether work is due.
    pub async fn remove(&self) -> io::Result<()> {
        #[cfg(unix)]
        {
            unix::update(self.clone(), None).await
        }
        #[cfg(windows)]
        {
            windows::remove(self).await
        }
    }
}

impl Launch {
    fn checked(program: &Path, args: &[String]) -> io::Result<Self> {
        let program = program
            .to_str()
            .filter(|_| program.is_absolute())
            .ok_or_else(|| invalid("scheduler requires an absolute Unicode executable path"))?;
        for value in std::iter::once(program).chain(args.iter().map(String::as_str)) {
            if value.chars().any(char::is_control)
                || value.contains(['\u{fffe}', '\u{ffff}'])
                || (cfg!(windows) && value.contains('%'))
                || (cfg!(target_os = "linux") && value == ";")
            {
                return Err(invalid("scheduler cannot represent this path or argument"));
            }
        }
        Ok(Self {
            program: program.into(),
            args: args.to_owned(),
        })
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(any(target_os = "macos", windows, test))]
fn xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(any(target_os = "macos", test))]
fn agent(label: &str, job: &Launch) -> String {
    let arguments = std::iter::once(&job.program)
        .chain(&job.args)
        .map(|arg| format!("<string>{}</string>", xml(arg)))
        .collect::<String>();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>{label}</string>
<key>ProgramArguments</key><array>{arguments}</array>
<key>RunAtLoad</key><true/>
<key>StartCalendarInterval</key><dict/>
<key>ProcessType</key><string>Background</string>
</dict></plist>
"#
    )
}

#[cfg(any(target_os = "linux", test))]
fn service(job: &Launch) -> String {
    let arguments = std::iter::once(&job.program)
        .chain(&job.args)
        .map(|arg| {
            let literal = arg
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('%', "%%");
            format!("\"{literal}\"")
        })
        .collect::<Vec<_>>()
        .join(" ");
    // ':' disables environment expansion. Double '%' separately to
    // disable specifier expansion even inside quoted arguments.
    format!(
        "[Unit]\nDescription=Kuru wake-up\n[Service]\nType=oneshot\nExecStart=:{arguments}\nStandardOutput=null\nStandardError=null\n"
    )
}

#[cfg(any(target_os = "linux", test))]
const TIMER: &str = "\
[Unit]
Description=Kuru wake-up
[Timer]
OnCalendar=*-*-* *:*:00
AccuracySec=1s
Persistent=true
[Install]
WantedBy=timers.target
";

#[cfg(any(windows, test))]
fn task(sid: &str, program: &str, arguments: &str) -> Vec<u8> {
    let document = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<Triggers><TimeTrigger>
<Repetition><Interval>PT1M</Interval></Repetition>
<StartBoundary>2020-01-01T00:00:00</StartBoundary>
</TimeTrigger></Triggers>
<Principals><Principal id="Owner">
<UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel>
</Principal></Principals>
<Settings>
<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
<StartWhenAvailable>true</StartWhenAvailable>
<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
</Settings>
<Actions Context="Owner"><Exec><Command>{}</Command><Arguments>{}</Arguments></Exec></Actions>
</Task>"#,
        xml(program),
        xml(arguments)
    );
    std::iter::once(0xfeffu16)
        .chain(document.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect()
}

#[cfg(test)]
mod tests;
