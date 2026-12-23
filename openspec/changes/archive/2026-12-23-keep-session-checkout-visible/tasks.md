# Tasks

## 1. Keep the destination readable

- [x] 1.1 Reproduce the missing live checkout pair in a rendered row with a long title and a full session ID. Confirm the existing linked-worktree PTY regression on the PR.
- [x] 1.2 Show state and checkout together ahead of the title, retain filtering, then check the focused picker and shell-root PTY fixtures. Inspect native test selection for the changed lines.

The complete branch selected both native PTYs. In an isolated replay the picker source and unit fixture alone missed both. The companion selector change recognizes the displayed match-arm fields and selects both PTYs along with the narrow fork check.
