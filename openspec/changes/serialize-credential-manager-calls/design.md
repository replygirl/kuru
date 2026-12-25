# Design

## Context

`Vault::create` holds the alias lock and makes its calls in order on one thread, so nothing else in Kuru touches those records. It still saw one of its own records missing, or a deleted one present. `NativeSecretErrorKind::NotFound` and `Stale` both become `ItemError::Stale`, so the message says "changed" for either.

The Windows backend's maintainers measured the same loss against the Win32 API in [windows-native-keyring-store #20](https://github.com/open-source-cooperative/windows-native-keyring-store/issues/20). Ten threads on 400 different credentials left 38 to 54 behind after successful deletes, and ten processes left more. One thread left none, and neither did any run that held one named mutex around every call. Their fix, #21, is merged but unreleased: 1.1.0 is the latest version and the one Kuru pins.

## Goals / Non-Goals

**Goals:** stop Kuru's own calls from overlapping, across threads and processes.

**Non-Goals:** protect against other software, change macOS or Linux, or retry a call whose result looks wrong.

## Decisions

- **Lock each backend call.** The measurement shows this is enough. Holding the lock for a whole login or logout would block other aliases during network requests.
- **Use a named mutex, not a lock file.** The credential set belongs to the Windows user, while Kuru's data directory can be configured. A mutex is also released when its holder exits.
- **Reuse the upstream mutex name.** Kuru then also excludes other programs that use the fixed crate, and older Kuru versions keep working beside a later one that relies on the crate's own lock. Windows mutexes are recursive on a thread, so holding both is safe.
- **Grant the user explicitly.** A mutex made by an elevated process can otherwise refuse the same user's ordinary process.
- **Wait without a deadline.** The wait ends when the holder finishes or exits. A deadline would turn a slow machine into a failed login.
- **Do not patch the dependency.** An unreleased git revision would replace an exact crates.io pin.

## Integration contract

`PlatformBackend` is the only code that opens a `keyring::Entry`, and it opens one only while holding the lock. The lock lives in `kuru-platform::windows` behind a safe guard that cannot move to another thread, because Windows requires the owning thread to release a mutex.

## Risks / Trade-offs

- [A suspended process holds the lock] → Other Kuru credential calls wait until it resumes or exits. The lock covers one local call, so the window is short.
- [Other software writes credentials at the same moment] → Generation checks still stop a lost update from being reported as success.
