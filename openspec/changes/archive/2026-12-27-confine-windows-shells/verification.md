# Verification

## 1. Native authority and lifetime [critical]

- [x] 1.1 @integration (agent) run stock Windows PowerShell and a descendant on Windows x64 and Arm64 -> module imports, ordinary control, effective isolation, Job membership and removal of bootstrap storage before user code observed. Keep ownership if setup fails after registration or after process creation
- [x] 1.2 @integration (agent) compare synthetic private records and local listeners with and without network permission -> local connections and private reads fail for both restrictive profiles and their descendants
- [x] 1.3 @integration (agent) cancel or time out a running tree and stop a background command -> the owner observes termination and releases its scratch and reservations

## 2. File operations [critical]

- [x] 2.1 @integration (agent) exercise the live command channel using retained local directories and real PowerShell -> normal files are readable, read-only refuses all writes, workspace-write permits workspace, extra and temporary writes only
- [x] 2.2 @integration (agent) exercise aliases, new protected paths, nested private trees, instructions and user configuration -> denied operations preserve the protected objects
- [x] 2.3 @unit (agent) send incomplete, oversized and unrecognized requests -> bounded failure with no unauthorized effect

## 3. User-visible outcome [critical]

- [x] 3.1 @e2e (agent) run the command line with a supported profile and with a missing prerequisite -> applied scope appears only for the first, pre-execution refusal leaves the other marker absent
- [x] 3.2 @integration (agent) exercise ordinary launches, headless and managed decisions, job startup and retry diagnostics -> preserve default authority, no automatic widening and accurate effect reporting, including a failed final handoff after process cleanup
- [x] 3.3 @regression (agent) check the tool description, approval text and documentation -> user and actor can identify the Windows file and network limits

### Native observations

- [The prerequisite](https://github.com/replygirl/kuru/pull/541) ran stock Windows PowerShell and its child on [Windows x64](https://github.com/replygirl/kuru/actions/runs/52163087126/job/161300637129) and [Windows Arm64](https://github.com/replygirl/kuru/actions/runs/52163087126/job/161300637144). An unrestricted control reached the synthetic records and endpoints. The restricted process and descendant failed direct access and could not write to the retired Windows package storage. The process security environment test remains a comparison only.

- At [`fd5cd3b0a`](https://github.com/replygirl/kuru/commit/fd5cd3b0af6b8bd9be355e93c7f6a38464eef888), [Windows x64](https://github.com/replygirl/kuru/actions/runs/52168636390/job/161318495251) and [Windows Arm64](https://github.com/replygirl/kuru/actions/runs/52168636390/job/161318495387) confirmed that Kuru kept ownership of bootstrap storage if the executable was missing or folder lookup failed. When the suspended root could not enter its Job, the owner confirmed exit without user output before retiring storage.

- On that revision [Windows x64](https://github.com/replygirl/kuru/actions/runs/52168636390/job/161318495262) and [Windows Arm64](https://github.com/replygirl/kuru/actions/runs/52168636390/job/161318495354) each passed 668 connector unit tests and six integration tests. Five opt-in or child tests were ignored in the unit target. Foreground and background calls under both profiles kept synthetic credentials, the service record, named pipes and both loopback address families closed. Unrestricted controls reached them. Both network settings were checked. The suspended token check covers the outbound internet capability. No public internet service was contacted by this fixture.

- Read-only denied writes. Workspace-write changed the live project, extra and scratch roots. Protected names, links, configuration, private paths and an outside marker stayed unchanged. In [an earlier run](https://github.com/replygirl/kuru/actions/runs/52166717934) redirected expressions produced no file. The revised check read back multiple records with overwrite and append, verified empty output and removed the file.

- Both hosts observed a live descendant before timeout, stop and cancellation. The tests checked release of the held invocation and removal of scratch, then separately held a scratch file open to verify cleanup failure reporting. A short writer failed the first and last flush independently. A failed release preserved possible effects after the owner settled.

- The [Windows x64](https://github.com/replygirl/kuru/actions/runs/52168636390/job/161318495267) CLI checks confirmed the unrestricted default and both profiles. The data tree for all local Kuru profiles stayed private. A missing additional root stopped the launch before the marker write.

### Local checks

- On macOS Arm64, the managed shell settings case, three CLI cases and six composer PTY cases passed. These checked authority selection, session grants, denial, cancellation, redaction and the distinction between a setup refusal and a partial write. Twenty job tests passed with one child helper ignored.
- In a disposable PowerShell 7.7.1 process on macOS, a zero release byte produced no user output or file requests. The successful run exercised 23 request and reply pairs over two inherited pipes. A separate pipeline test reproduced the Windows redirection failure when PowerShell skipped the end step. The updated functions wrote the expected records in that case. Native Windows evidence is above.
- Clippy passed for the host and Windows x64 in the connector and platform packages and for Windows Arm64 in the platform package. Repository tooling checks and the documentation build and content checks passed.
