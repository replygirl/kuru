# Verification

## 1. Checked session scope [critical]

- [x] 1.1 @integration (agent) Exercise real memory from different workspaces including independent creation, fork and continuation -> A native CLI created sessions in the main and linked directories. Continuation followed the moved worktree, skipped a newer removed row and a newer main session, then selected a child forked into main after the checkout disappeared.
- [x] 1.2 @integration (agent) Try an unavailable or foreign workspace and a newer session elsewhere -> The embedded runtime fixture preserved its driver proof, selected ID and working directory when asked to resume a legacy main row or a newer foreign row. A missing local session gave an actionable listing command.

## 2. Observable commands [critical]

- [x] 2.1 @e2e (agent) Run native CLI selection and administration across linked and unverified checkouts -> The linked-worktree CLI fixture identified the main project on status and purge and required confirmation for the whole project. A second child warned before opening an independent project when the reverse record was wrong. The target store stayed absent.
- [x] 2.2 @integration (agent) Render the session picker for current, moved and unavailable rows -> A macOS PTY pair showed both live checkout labels and wrote different contents to the same relative marker filename. Test-backend frames also showed moved and unavailable rows with Unicode names and escaped controls.

## 3. Compatibility

- [x] 3.1 @regression (agent) Check existing session behavior, native path separation, targeted lint, formatting, docs and specs -> macOS passed three picker checks, six native CLI checks, native path separation, six runtime checks and the live two-PTY fixture. Memory, runtime and TUI host and Windows-target lint and typechecks passed along with formatting, docs build and links, repository metadata and managed Cospec checks. Native Linux, ConPTY and workspace coverage remain for CI.
