# Verification

## 1. Validate and review tool selection [critical]

- [x] 1.1 @integration (agent) Run core configuration and schema tests -> `mise run //packages/kuru-core:test` passed 112 tests on macOS, including matcher shape parity, redacted event and entry diagnostics, and changed authority digests for tool or alias edits.
- [x] 1.2 @runtime (agent) Change only the matcher after persistent approval -> `mise run //apps/kuru-tui:test -- --test trust changing_only_the_hook_matcher` passed. The CLI reported stale approval and refused a run before opening memory. Both wrong-type and malformed-glob diagnostics named the entry without printing the private command, arguments or pattern.

## 2. Dispatch only selected hooks [critical]

- [x] 2.1 @integration (agent) Run connector subprocess tests -> `mise run //packages/kuru-connectors:test -- hook` passed 18 tests on macOS. An unmatched command left no launch marker or budget change and matched and suppressed observations kept the configured indexes.
- [x] 2.2 @eval (agent) Drive native, parallel and MCP tools through the harness -> two loopback servers offered `mutate`. The selected denial kept the protected server at zero calls and the public server got one. A parallel search spent neither of the two hooks available for the two file reads. All three receipts kept call order.
- [x] 2.3 @regression (agent) Exercise lifecycle behaviors with portable fixtures -> `mise run //packages/kuru-runtime:test -- hook` passed 34 tests on macOS, including dream cancellation and child cleanup, retry, private annotation and parallel post-hook behavior.
- [~] 2.4 @runtime (agent) Run the cases and example hooks on the remaining native test platforms -> defer: this host runs macOS. Linux and Windows CI must run the connector and runtime suites, including the stock PowerShell example and Windows dream cancellation fixture, before native support is verified.

## 3. Publish a usable protocol

- [x] 3.1 @integration (agent) Exercise the published example for the local platform -> the final connector hook suite passed 19 macOS tests. It loaded the POSIX shell example directly from the public page, skipped a read and denied a deletion with one invocation. Windows execution is tracked under 2.4.
- [x] 3.2 @manual (agent) Build and check the documentation and inspect the published reference -> `mise run docs:check` passed. The local build includes the hook reference, both platform examples, matching rules, request format, ordered decisions, limits and failures. Artifact, link and anchor checks passed.
- [x] 3.3 @regression (agent) Check formatting, host and Windows lint and cospec -> `mise run format:check`, `mise run lint:rust`, `mise run lint:windows`, strict change validation and `mise run cospec:managed:check` passed. Target lint checks compilation only. Workspace coverage is left to the PR CI jobs to avoid competing local writers. Deterministic scripted providers exercise hook outcomes without a live login.
