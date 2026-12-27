# Verification

## 1. Independent host review [critical]

- [x] 1.1 @regression (agent) Run the sample against a nested instruction source before and after the correction -> The host receives a private manifest during the turn, including after separate startup approval. A rejection or newly instructed mutation writes nothing.
- [x] 1.2 @e2e (agent) Reopen the fixture after one-use trust and exercise ordinary permission and cancellation flows -> No trust persists to a new invocation. Decision scopes, tool denials, cancellation and session reuse remain effective.
- [x] 1.3 @eval (agent) Inspect the sample prompt and public event boundaries -> A tool answer cannot consent to an instruction. The sample shows the safe manifest without leaking private contents or exposing persistent approval.

## 2. Launch and documentation

- [x] 2.1 @runtime (agent) Compare SDK and CLI worktree and external agent startup warnings -> The same launch conditions emit the same reason before the affected use.
- [x] 2.2 @integration (agent) Check the host example, account commands and links, supported target compilation and repository tasks -> The sample compiles and explains the data directory, destination review and bounded offer contract.

## Evidence

- The first two new CLI tests ran on macOS Arm64 against the unmodified SDK with the test supervisor snapshot and synthetic loopback service. Both failed as expected. The host reached a completed “Final answer” without presenting the supplemental manifest, and the separate diagnostics case opened and created memory without the Git worktree or disabled-agent warnings.
- After the change, `mise exec -- env KURU_TEST_SUPERVISOR_PREPARED=1 cargo test --locked --all-features -p kuru --test cli -- rust_host_ control_nested_manifest_requires_distinct_trust_and_cannot_be_delegated one_sided_worktree_warns_before_opening_independent_memory --test-threads=1` passed all seven cases. The built host launched its own memory service. Supplemental trust activated the nested instruction in the model request and returned the original mutation for replanning. A new launch presented the manifest again. The ordinary tool word `once` rejected the instruction and cancellation settled as cancelled. No launch wrote the target.
- The test host displayed the instruction path only in the private offer. Its contents stayed out of the display and no manifest path appeared in JSON public events. The control case refused delegation and an incorrect answer. Existing startup, tool approval, denial, cancellation, reuse and batch limits remained intact.
- The SDK and CLI both reported an unverified Git link first. The demo SDK also identified the disabled agent and its missing setting. The isolated executable accepted both documented command forms with `--help` and created no data directory. No account operation or live provider was used.
- Under mise, `cargo clippy --locked -p kuru --all-features --all-targets -- -D warnings` and the corresponding host `cargo check` passed. The Windows x64 target passed the same Clippy command with the repository stand-in C tools. `mise run lint:tooling ::: format:code ::: docs:check ::: cospec:managed:check` and `git diff --check` passed. This includes VitePress, the authentication link, formatting, the repository guard and managed files. Native Windows and Linux sample behavior and the combined coverage gate remain with CI.
