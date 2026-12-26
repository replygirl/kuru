use super::{Command, Profile, io};
use std::{collections::BTreeSet, ffi::OsString, path::Path};

// XNU can change group and session directly through posix_spawn attributes.
// fork/exec works without granting this separate path out of the owned group.
const BASE: &str = r#"
(version 1)
(deny default)
(allow process-fork)
(allow signal (target same-sandbox))
(allow process-exec (subpath "/usr/bin") (subpath "/bin"))
(allow file-read* (literal "/") (literal "/private/var/select/sh")
    (subpath "/usr/lib") (subpath "/usr/bin") (subpath "/usr/share")
    (subpath "/bin") (subpath "/System/Library")
    (literal "/private/etc/ssl/openssl.cnf")
    (literal "/dev/null") (literal "/dev/urandom"))
(allow file-write-data (literal "/dev/null"))
(allow sysctl-read (sysctl-name "kern.argmax") (sysctl-name "hw.ncpu")
    (sysctl-name "hw.memsize") (sysctl-name "hw.pagesize_compat")
    (sysctl-name "hw.pagesize") (sysctl-name "hw.machine")
    (sysctl-name "kern.version") (sysctl-name "kern.hostname")
    (sysctl-name "kern.ostype") (sysctl-name "kern.osrelease"))
(deny file-link file-clone)
(deny syscall-unix (syscall-number SYS_setsid) (syscall-number SYS_setpgid)
    (syscall-number SYS_posix_spawn))
"#;

const NETWORK: &str = r#"
(allow file-read* (literal "/private/etc/hosts") (literal "/private/etc/resolv.conf")
    (literal "/private/etc/ssl/cert.pem"))
(allow network-outbound (remote ip "*:*") (literal "/private/var/run/mDNSResponder"))
(deny network-outbound (remote ip "localhost:*"))
"#;

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "invalid native restriction")
}

// This accepts trusted, literal ASCII component names only. SBPL regexes
// are case-sensitive. User-selected paths are passed separately via -D.
fn components(names: &[&str], prefixes: &[&str], suffix: &str) -> io::Result<String> {
    let mut patterns = Vec::new();
    for (collection, suffix) in [(names, ""), (prefixes, "[^/]*")] {
        for name in collection {
            if name.is_empty() {
                return Err(invalid());
            }
            let mut pattern = String::new();
            for ch in name.chars() {
                match ch {
                    'a'..='z' => pattern.extend(['[', ch, ch.to_ascii_uppercase(), ']']),
                    '.' => pattern.push_str("[.]"),
                    '-' | '_' | '0'..='9' => pattern.push(ch),
                    _ => return Err(invalid()),
                }
            }
            pattern.push_str(suffix);
            patterns.push(pattern);
        }
    }
    if patterns.is_empty() {
        return Err(invalid());
    }
    Ok(format!(r##"(regex #"/({}){suffix}")"##, patterns.join("|")))
}

fn parameter(command: &mut Command, key: &str, path: &Path) -> io::Result<String> {
    if !path.is_absolute() || path.parent().is_none() || path.to_str().is_none() {
        return Err(invalid());
    }
    let mut value = OsString::from(format!("{key}="));
    value.push(path);
    command.arg("-D").arg(value);
    Ok(format!("(param \"{key}\")"))
}

pub(super) fn command(profile: &Profile<'_>, source: &str) -> io::Result<Command> {
    let mut command = Command::new("/usr/bin/sandbox-exec");
    let mut policy = String::from(BASE);
    if profile.network {
        policy.push_str(NETWORK);
    }
    let mut pinned = BTreeSet::new();
    let mut parents = BTreeSet::new();
    for (index, root) in std::iter::once(profile.workspace)
        .chain(profile.scratch)
        .chain(profile.additional.iter().copied())
        .enumerate()
    {
        let path = parameter(&mut command, &format!("ROOT{index}"), root)?;
        parents.extend(root.ancestors().skip(1).filter(|p| p.parent().is_some()));
        policy.push_str(&format!(
            "(allow file-read* process-exec (subpath {path}))\n"
        ));
        if profile.scratch.is_some() {
            policy.push_str(&format!("(allow file-write* (subpath {path}))\n"));
            pinned.insert(root);
        }
    }
    // The shell checks each component for cd. Allow stat without file data
    // or directory listing outside an approved tree.
    for (index, parent) in parents.into_iter().enumerate() {
        let path = parameter(&mut command, &format!("PARENT{index}"), parent)?;
        policy.push_str(&format!("(allow file-read-metadata (literal {path}))\n"));
    }
    let hidden = parameter(&mut command, "HIDDEN", profile.hidden)?;
    // The private socket directory lives outside the data directory.
    // A network rule alone does not prevent unlinking the listener.
    let mut prefixes = profile.hidden_prefixes.to_vec();
    prefixes.push(crate::local_ipc::PRIVATE_PREFIX);
    // A workspace or additional root can include the user's Library.
    let mut names = profile.hidden_names.to_vec();
    names.push("keychains");
    // A root below a reserved component would otherwise look usable
    // even though the kernel will deny every operation below it.
    for root in std::iter::once(profile.workspace)
        .chain(profile.additional.iter().copied())
        .chain(profile.scratch.and_then(Path::parent))
    {
        for name in root.iter() {
            let name = name.to_string_lossy().to_ascii_lowercase();
            if names.contains(&name.as_str())
                || prefixes.iter().any(|prefix| name.starts_with(prefix))
                || name.starts_with(super::SCRATCH_PREFIX)
                || (profile.scratch.is_some() && profile.protected_names.contains(&name.as_str()))
            {
                return Err(invalid());
            }
        }
    }
    let ancestor = components(&names, &prefixes, "/")?;
    let boundary = components(&names, &prefixes, "$")?;
    let names = components(&names, &prefixes, "(/|$)")?;
    let mut scratch = components(&[], &[super::SCRATCH_PREFIX], "(/|$)")?;
    if let Some(path) = profile.scratch {
        let current = parameter(&mut command, "SCRATCH", path)?;
        scratch = format!("(require-all {scratch} (require-not (subpath {current})))");
    }
    policy.push_str(&format!(
        "(deny file-read* process-exec file-write* (subpath {hidden}) {names} {scratch})\n"
    ));
    // Allow lstat of the boundary entry already visible in a listing.
    // Never open that directory or grant metadata below a hidden ancestor.
    let roots = (0..(1 + usize::from(profile.scratch.is_some()) + profile.additional.len()))
        .map(|index| format!("(subpath (param \"ROOT{index}\"))"))
        .collect::<Vec<_>>()
        .join(" ");
    policy.push_str(&format!(
        "(allow file-read-metadata (require-all (require-any {roots}) {boundary} (require-not {ancestor})))\n"
    ));
    policy.push_str(&format!("(deny file-read* (subpath {hidden}) {scratch})\n"));
    let protected = components(profile.protected_names, &[], "(/|$)")?;
    policy.push_str(&format!("(deny file-write* {protected})\n"));
    if let Some(path) = profile.protected {
        let protected = parameter(&mut command, "PROTECTED", path)?;
        policy.push_str(&format!("(deny file-write* (subpath {protected}))\n"));
    }
    // A writable ancestor could otherwise be renamed, moving a protected
    // subtree to a name outside its denial. Stop at the filesystem root.
    for path in std::iter::once(profile.hidden).chain(profile.protected) {
        pinned.extend(path.ancestors().skip(1).filter(|p| p.parent().is_some()));
    }
    for (index, root) in pinned.into_iter().enumerate() {
        let path = parameter(&mut command, &format!("PIN{index}"), root)?;
        policy.push_str(&format!("(deny file-write* (literal {path}))\n"));
    }

    command
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C");
    if let Some(scratch) = profile.scratch {
        for key in ["TMPDIR", "TMP", "TEMP", "HOME"] {
            command.env(key, scratch);
        }
    }
    // Only the trusted interpreter can write this byte before the requested
    // source runs. No policy path or source is interpreted as launcher code.
    command
        .current_dir(profile.workspace)
        .arg("-p")
        .arg(policy)
        .args([
            "/bin/sh",
            "-c",
            "printf R || exit 125; exec /bin/sh -c \"$1\"",
            "sh",
            source,
        ]);
    Ok(command)
}
