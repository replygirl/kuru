# Tasks

## 1. Accept repository branch dispatches

- [x] 1.1 Update both workflow conditions and connector preflight. Check the actual permission checkpoint and the harness executable accept branch dispatches and still reject other event types, tags, other repositories and reruns.
- [x] 1.2 Align scoped Codex, Claude Code and OpenCode commands for the two workflows, verify matching allow lists and document branch usage in docs/development.md.

## 2. Verify integration

- [x] 2.1 Run the affected test suites, format, tooling lint and docs checks. Record the results and any outstanding live checks. The archive commit follows this one.

## Evidence

- Connector and runtime lint, all 816 ordinary connector tests, the six offline harness tests, formatting, workflow and repository lint, docs build and content checks passed.
- Exercised both executables without credentials, checked all three assistant configurations and dispatched both jobs on the same branch commit. The workflow checks and links are in verification.md.
- Reconciled service receipts for 96 baseline decisions and 97 Flex calls. Their combined estimated cost was $0.013986944. These runs measured branch dispatch and the installed control. No candidate or outer band was requested.
