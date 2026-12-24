# Tasks

## 1. Connect displayed choices

- [x] 1.1 Reproduce an edit that rearranges existing labels without changing their spelling. Check the missing native filters in both the synthetic Git fixture and the actual application diff.
- [x] 1.2 Match whole status fields, including old spellings, in existing local selections. Verify unrelated names and empty selection fallback, compare measured plans and run the planner, tooling and docs checks.

## Observed

The minimal Git replay originally selected only the edited test. It now includes both old and new labels plus the unchanged status in either position, excludes a substring and an unrelated phrase, and preserves a full package run when no direct test matches. With only the session picker change staged on d07e80e3c the local filter grew from 71 to 84 names. Both native worktree tests and the 80-column fork case are included. The full planner selected one worker in 6.50 seconds. Replays of the SQL, shell, full worktree and image fixtures kept all former matches.

All 31 repository validation tests passed on macOS after moving the repeated Git output captures off the test stack. Tooling, formatting and docs checks passed. Full main coverage and other native hosts run remotely.
