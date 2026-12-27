# Verification

## 1. Native authority and lifetime [critical]

- [ ] 1.1 @integration (agent) run stock Windows PowerShell and a descendant on Windows x64 and Arm64 -> module imports, ordinary control, effective isolation, Job membership and removal of bootstrap storage before user code observed. Keep ownership if setup fails after registration or after process creation
- [ ] 1.2 @integration (agent) compare synthetic private records and local listeners with and without network permission -> local connections and private reads fail for both restrictive profiles and their descendants
- [ ] 1.3 @integration (agent) cancel or time out a running tree and stop a background command -> the owner observes termination and releases its scratch and reservations

## 2. File operations [critical]

- [ ] 2.1 @integration (agent) exercise the live command channel using retained local directories and real PowerShell -> normal files are readable, read-only refuses all writes, workspace-write permits workspace, extra and temporary writes only
- [ ] 2.2 @integration (agent) exercise aliases, new protected paths, nested private trees, instructions and user configuration -> denied operations preserve the protected objects
- [ ] 2.3 @unit (agent) send incomplete, oversized and unrecognized requests -> bounded failure with no unauthorized effect

## 3. User-visible outcome [critical]

- [ ] 3.1 @e2e (agent) run the command line with a supported profile and with a missing prerequisite -> applied scope appears only for the first, pre-execution refusal leaves the other marker absent
- [ ] 3.2 @integration (agent) exercise ordinary launches, headless and managed decisions, job startup and retry diagnostics -> preserve default authority, no automatic widening and accurate effect reporting, including a failed final handoff after process cleanup
- [ ] 3.3 @regression (agent) check the tool description, approval text and documentation -> user and actor can identify the Windows file and network limits
