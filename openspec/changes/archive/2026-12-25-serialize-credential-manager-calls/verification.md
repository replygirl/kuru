# Verification

## 1. Concurrent changes to different credentials all take effect [critical]

- [x] 1.1 @regression (agent) On Windows without the lock, change records for different accounts from ten threads through the real Credential Manager -> Every operation reported success, yet 18, 20 and 6 of 400 deleted records were stored again afterwards (windows-latest jobs 160000900749 and 160007541301, and the Windows job of run 51760709017).
- [x] 1.2 @regression (agent) Run that test on Windows with the lock -> All 400 records passed and none remained (windows-latest job 160023961441). The committed test uses 200 records to take about five seconds, and runs in this change's Windows jobs.
- [x] 1.3 @regression (agent) On one Windows runner, repeat the OAuth tests that failed in CI in alternating batches of three processes with and without the lock -> Job 160057805447 ran each mode 348 times. Without the lock there were 109 credential mismatches, including all three messages seen in CI. With the lock there were none. Later batches in both modes also failed with "native secret store is unavailable", which fits upstream's report that leftovers eventually block every write.
- [x] 1.4 @integration (agent) Repeat those tests with only the lock on a fresh Windows runner -> 333 runs, none failed (windows-latest job 160076897933). The "unavailable" errors in 1.3 therefore came from the unlocked batches.

## 2. The lock covers every caller and always ends

- [x] 2.1 @integration (agent) Probe the lock from another thread and from another process while it is held -> Both found it held (windows-latest job 160023961441).
- [x] 2.2 @integration (agent) Let a process exit while it holds the lock -> The next caller acquired it (windows-latest job 160023961441).
- [x] 2.3 @unit (agent) Lint the platform package for macOS, Windows x64 and Windows on Arm -> Clippy reported nothing on any of the three.
- [x] 2.4 @benchmark (agent) Time 100 creates and deletes on Windows with and without the lock -> One thread took 2,672 ms without and 2,663 ms with it. Ten threads took 341 ms without, leaving 5 deleted records behind, and 2,821 ms with it, leaving none. 1,000 uncontended locks took 17 ms (run 51769332482).

## 3. Other hosts are unchanged

- [x] 3.1 @integration (agent) Repeat the OAuth tests that failed in CI on macOS, without the change -> 15 of 15 runs passed. The defect was not observed on macOS.
- [x] 3.2 @integration (agent) Run the platform credential tests on macOS and Ubuntu with the change -> The native store test passed on macos-latest job 160076897991 and ubuntu-latest job 160076897953, and all 152 platform tests passed on macOS locally.

## 4. Windows on Arm

- [~] 4.1 @integration (agent) Run the OAuth tests on windows-11-arm, where main failed -> defer: pull request checks have no Windows on Arm job. Main's full CI runs these tests there after the merge.
