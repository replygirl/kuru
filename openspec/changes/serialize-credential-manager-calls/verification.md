# Verification

## 1. Concurrent changes to different credentials all take effect [critical]

- [ ] 1.1 @regression (agent) On Windows without the lock, create, replace and delete records for different accounts from several threads through the real Credential Manager -> at least one operation fails or a deleted record remains
- [ ] 1.2 @regression (agent) Run the same test on Windows with the lock -> every operation succeeds and no record remains
- [ ] 1.3 @integration (agent) Run the two OAuth tests that failed in CI on Windows with the lock -> both pass

## 2. The lock covers every caller and always ends

- [ ] 2.1 @integration (agent) Probe the lock from another thread and from another process while a native call holds it -> both find it held
- [ ] 2.2 @integration (agent) Let a thread and a process exit while holding the lock -> the next caller acquires it
- [ ] 2.3 @unit (agent) Lint and type-check the platform package for the host, Windows x64 and Windows on Arm -> no diagnostics

## 3. Other hosts are unchanged

- [ ] 3.1 @integration (agent) Run the platform and connector credential tests on macOS and Ubuntu -> they pass as before
