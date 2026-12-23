# Verification

## 1. Restore activation [critical]

- [x] 1.1 @regression (agent) exercise the native remap, historical dirty restore and managed backup cases that failed at publication with a held progress handle -> macOS passed historical dirty restore, live managed backup and remapped restore under fresh authority. Windows jobs 158466876335 and 158466876342 failed before this fix. Native Windows confirmation awaits the updated PR.
- [x] 1.2 @integration (agent) hold an additional stage or observation handle during final publication, then exercise independent successful publication and cancellation -> The new native test failed before the ownership change on macOS. It now rejects a worker, an observer and cancellation without publication, and verifies release and the same moved identity on success.
- [x] 1.3 @runtime (agent) run the native restore cancellation and original dataset checks -> Dropped restore, cleanup lease observation and pinned copy/restore/fsck passed on macOS in the same seven-test memory run.

## 2. Compatibility

- [x] 2.1 @equivalence (agent) run formatting, host and Windows-target lint, repository and documentation checks -> Formatting, host and Windows-target memory lint, repository and docs checks passed. Cross-target lint does not exercise Windows directory locks.

- [x] 2.2 @e2e (agent) invoke backup and remapped restore through the actual command, then resume from the remapped store -> The real CLI offline backup, remap and resume test passed on macOS, alongside headless exit-dream cancellation and retry.
