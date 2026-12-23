# Tasks

## 1. Select tests for Rust name collisions

- [x] 1.1 Reproduce a masked call with a second edited test, then cover function and receiver changes, qualified calls and downstream use.
- [x] 1.2 Resolve the ambiguity without an application-specific name list. Check the real restore diff, compare selection size across recent changes and preserve existing fallbacks.
- [x] 1.3 Follow an affected operation through a Rust subcommand match arm into its literal argv fixture. Verify that a neighboring command and ordinary strings stay out of that selection.
- [x] 1.4 Run selector and delivery checks, verify formatting, docs and strict cospec, and record the results.

## Evidence

- The temporary Git fixture initially selected only `edited_case` and then only `touched`. After the changes both the collision and subprocess expectations passed, including a helper, a dependent crate, a wrapped receiver signature and unrelated controls.
- Replayed eight workspace diffs through `pr-impact.sh`. The original 4,443 matches were all retained. The revised trace added 52. The unrestricted collision experiment was discarded because one selection rose from 192 to 897 with that rule. The revised trace retains 192 for that diff.
- On 6c0aaacc to a7a08dcd, the workspace trace rose from one test to seven. It now includes both existing memory regressions and the CLI remap test. This measures selected names independently of platform test execution.
- The PR planner and runner fixture tests, format check, delivery Clippy and shell lint, repository validation, documentation build and links passed on macOS. Native CI for the final commit is pending.
