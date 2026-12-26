# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Remove a synthetic chunk from a stable login and call explicit logout -> The synthetic loopback test failed at logout with incomplete credential chunks after deleting the first chunk. It now reports local deletion and an invalid credential. The revocation counter stays at two before and after partial logout and a second read finds no entry.
- [x] 1.2 @integration (agent) Try changed, unreadable and missing accounts with neighboring credentials -> An incorrect generation beyond the first gap blocked deletion, and a neighboring login survived exact cleanup. Missing and stale mutations produced distinct causes. Store denial and unavailable-service cases retained their classifications.
- [x] 1.3 @integration (agent) Verify ordinary logout and crash recovery -> 20 host cases passed for local logout, cancellation, rotation, publication recovery, subscription markers and isolation. Host connector Clippy with warnings denied and docs:check passed. Native Windows is a CI check. The guide explains provider revocation when no authenticated account record survives.
