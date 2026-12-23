# Verification

## 1. Bounded handoff [critical]

- [x] 1.1 @regression (agent) advance the real message reader with successive work frames for longer than its previous deadline -> The unchanged reader rejected the first progress report with missing field identity (exit 101). The same paused-clock exchange passed after the fix and required the final proof after three 90-second advances over a 120-second interval.
- [x] 1.2 @integration (agent) drive a stalled, repeated, incomplete or invalid exchange and a dropped channel -> Duplex tests for silence, incomplete and oversized frames, invalid JSON, non-increasing progress, growth, truncation and connection loss passed. A 3 MiB plus 5 byte transfer produced four advances, byte-identical output and the expected digest. A dropped reader preserved the worker error.
- [x] 1.3 @equivalence (agent) check the Windows target, delivery suite and fixture limits -> Windows-target and host delivery Clippy passed. The complete host delivery task passed 512 tests with two ignored, including the historical launch backstop and framing checks.
- [~] 1.4 @runtime (agent) exercise real native helper publication, recovery and interrupted moves on Windows -> defer: local host is macOS. The scheduled Windows runner must execute the native private pipe, retained image and interrupted rename cases on this revision.
