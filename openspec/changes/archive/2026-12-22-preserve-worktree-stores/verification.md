# Verification

## 1. Source preservation [critical]

- [x] 1.1 @integration (agent) Open and export a checked older schema on embedded Dolt -> The embedded schema 10 fixture exported the existing session, refused driver and ordinary mutations, and preserved the native head, refs, catalog and schema.
- [x] 1.2 @integration (agent) Capture and independently verify a named native backup -> Independent verification matched the previous physical instance, directory, scope, revision and schema. The held owner and pre-cancelled requests both failed before publication.

## 2. Named operations [critical]

- [x] 2.1 @e2e (agent) Launch sessions after linking a checkout with private memory -> Headless commands and the first Unix terminal frame showed the earlier-store command once. The next launch suppressed it and shared export omitted the old dialogue.
- [x] 2.2 @e2e (agent) List, export, back up and purge the named store through the CLI -> The CLI listed the earlier session, exported its transcript and memory and verified its backup after confirmed removal. Unsupported commands, stale resume, a wrong root and missing confirmation failed, and the shared session survived.

## 3. Compatibility

- [x] 3.1 @regression (agent) Check ordinary operations, notices, docs, lint, type checks and specifications -> On macOS the prepared supervisor passed 3 memory tests and 13 application tests, including ordinary purge, exports, restore and cross-worktree resume. Memory and TUI host and Windows-target lint, type checks, workspace format, documentation build and checks, managed cospec drift and repository checks passed. Native Windows and Linux runs and aggregate coverage remain CI work. All provider tests here used local fixtures.
