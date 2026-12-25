# Design

## Context

Kuru's alias lock already gives each alias one owner at a time, and logout returns only after its delete is verified. Even so, an owner could find its own record missing, back after a delete, or in an older version. `NotFound` and `Stale` both become `ItemError::Stale`, so the message says "changed" for all of these. The log of job 159981012596 therefore shows that a credential call inside `create` contradicted an earlier one, but not which of these happened.

The loss is in Credential Manager. Repeating the OAuth tests that failed in CI on one Windows runner, three processes at a time, gave 109 credential mismatches in 348 runs without the lock, including all three CI messages. The same number of runs with the lock gave none. Within a single process, 6 to 20 of 400 deleted records came back although every operation had succeeded.

The Windows backend's maintainers measured the same loss against the Win32 API in [windows-native-keyring-store #20](https://github.com/open-source-cooperative/windows-native-keyring-store/issues/20) and stopped it with one named mutex. Their fix, #21, is merged but unreleased: 1.1.0 is the latest version and the one Kuru pins. They also report that every write for the user fails once enough leftovers build up.

## Goals / Non-Goals

**Goals:** stop Kuru's own calls from overlapping, across threads and processes.

**Non-Goals:** protect against other software, change macOS or Linux, or retry a call whose result looks wrong.

## Decisions

- **Lock each backend call.** Both measurements show this is enough. A write's readback needs no wider lock, because only the alias owner changes that record. Locking whole operations took the same time in a direct comparison. Holding the lock for a whole login or logout would block other aliases during network requests.
- **Do not tie calls to one thread.** The pinned crate warns that calls on one entry from different threads can run out of order. With no other credential activity, 9,000 changes were each read from another thread without one wrong result. Each `Vault` operation, including a write and its readback, already runs in one blocking call.
- **Use a named mutex, not a lock file.** The credential set belongs to the Windows user, while Kuru's data directory can be configured. A mutex is also released when its holder exits.
- **Name the mutex for the user, in the global namespace.** The credential set follows the Windows user, so two sign-in sessions of one user share it and different users do not.
- **Reuse the upstream mutex name.** Kuru then also excludes other programs that use the fixed crate, and older Kuru versions keep working beside a later one that relies on the crate's own lock. Windows mutexes are recursive on a thread, so holding both is safe.
- **Grant the user explicitly.** A mutex made by an elevated process can otherwise refuse the same user's ordinary process.
- **Wait without a deadline.** The wait ends when the holder finishes or exits. A deadline would turn a slow machine into a failed login.
- **Do not patch the dependency.** An unreleased git revision would replace an exact crates.io pin. Remove Kuru's lock once it pins a release that contains #21.
- **Treat an abandoned mutex as acquired.** Its holder exited during one call. The lock guards no state of its own, and the alias's next reader settles an interrupted publication from the manifest.

## Integration contract

`PlatformBackend` is the only code that opens a `keyring::Entry`, and it opens one only while holding the lock. The lock lives in `kuru-platform::windows` behind a safe guard that cannot move to another thread, because Windows requires the owning thread to release a mutex.

## Risks / Trade-offs

- [Calls that used to overlap now queue] → Taking a free lock costs under 0.1 ms, and one write takes about 10 ms, so only simultaneous logins wait noticeably.
- [Credential Manager slows down as records accumulate] → With 300 other records stored, a read took 38 ms instead of 0.4 ms, with or without the lock. Records left behind by the defect add to this. The lock stops new ones and does not remove old ones.
- [A suspended process holds the lock] → Other Kuru credential calls wait until it resumes or exits. The lock covers one local call, so the window is short.
- [An elevated program using the fixed crate creates the mutex first] → An ordinary Kuru process may be refused during that one call. It reports the store as unavailable and changes nothing.
- [Other software writes credentials at the same moment] → Kuru cannot prevent this. Its checks catch a loss they can see, but a deleted record that returns later goes unnoticed.
