# Tasks

## 1. Finish genuine pending deletes

- [x] 1.1 Add a Windows regression using a delete-sharing handle and a paused timer in `update.rs`. Show the immediate pending result fails the completion case and that settlement never deletes a subsequent occupant.
- [x] 1.2 Limit read-only confirmation to uncertain removal after parent exit. Prove the published image and parent are still current before allowing terminal cleanup. Check release, continued denial, blocking and name reuse with native fixtures.
- [x] 1.3 Clarify when Windows retains recovery evidence in the installation guide and verify documentation and Windows-target lint.
