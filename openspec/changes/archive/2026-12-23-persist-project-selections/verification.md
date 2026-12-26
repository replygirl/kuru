# Verification

## 1. Persisted choices [critical]

- [x] 1.1 @e2e (agent) Save mode, model and effort in both targets and inspect fresh configuration -> The native CLI saved mode, model and effort to each file, inspected each fresh merged value, preserved unfamiliar names and reported both local-file and invocation overrides. The cold cache and memory directory remained absent.
- [x] 1.2 @integration (agent) Check omitted, false, literal default and invalid effort against the native parser and schema -> The core parser and schema cases distinguish omission, false, an effort named default, true and a managed default lock. All 81 core checks passed.
- [x] 1.3 @integration (agent) Change a commented file with unrelated authority and a prior trust approval -> The CLI preserved CRLF, a quoted key, comments and unrelated shell authority. Status stayed approved after the project and local writes.

## 2. Checked file handling [critical]

- [x] 2.1 @e2e (agent) Create an untracked local choice in a Git worktree -> Real Git tests passed for creation, existing ignores, a verified linked checkout with a nested pattern-shaped path, a hard-linked exclude warning and preservation of the index and .gitignore.
- [x] 2.2 @integration (agent) Exercise managed lock, invalid mode, tracked local, symlink and concurrent changes -> macOS fixtures rejected a managed lock, bad mode and key, symlink, hard link, deleted tracked local path, competing create, competing lock, in-place edit and replacement. Inspected distinct rejection and uncertainty paths in the platform publication match. Could not inject a native post-move I/O fault in the command.
- [~] 2.3 @e2e (agent) Run native commands for file creation, replacement and rejection on supported platforms -> defer: Hosted Linux and Windows require the stacked PR. On macOS all 14 focused CLI and library cases passed. Clippy passed on the host and Windows target, including all features and targets. Documentation and links passed.
