# Verification

## 1. Lifecycle proof [critical]

- [x] 1.1 @equivalence (agent) Run existing startup and child retirement checks including failure and cancellation paths -> Ownership survives through exact teardown and the next open operates normally.
- [x] 1.2 @regression (agent) Exercise poisoned whole-value recovery and interrupted compound progress -> A retained guard remains usable and incomplete evidence grants no mutation.
- [x] 1.3 @integration (agent) Exercise real pooled SQL, guarded attachment and outcome tests -> Accepted writes settle once. Lost replies retain the existing uncertainty boundary.
- [x] 1.4 @integration (agent) Exercise native backup staging and release -> Only the verified owner can activate or retire a stage.

## 2. Checks

- [x] 2.1 @integration (agent) Run scoped static, protocol pin, formatting and repository checks -> No changed contract or newly unreasoned assertion in the audited paths.

## Source audit

- The service and facade retain a precise owner, driver proof and immutable revision through each request. A poisoned pending receipt, transition or usage proof retains its existing error. The successor slot and the startup lease each hold one complete optional value. The RPC receipt tracker treats interrupted compound state as unknown and keeps the active registrations. No missing response can authorize a second write.
- The socket locator slices a validated fixed-width scope digest. Timing events stop at the last complete newline. Read and write loops advance by the number of bytes transferred against the same buffer. The file tail and diagnostic previews cap retention before slicing. The project link parser uses the byte position of an observed separator. Backup and provisioning hash only the chunks read and check archive padding after the decoder's byte position.
- Sealed values recover a nonce after checked length subtraction. The two halves of a key come from a fixed-size input. Historical alias lookups use indices generated from the checked, sorted digest list and the exact binary search result. No schema, protocol or sealing identifier is being changed.
- Pooled sessions and transaction wrappers implement borrowed dereference. Each receives its private connection at construction and only consuming operations or drop may take it. Continuation after a failed close still requires the existing exact reaper and lease proof.

## Observed results

On macOS Arm64 at `ffb38a76f` with these lifecycle edits and the companion store edits applied, `mise run //packages/kuru-memory:prefetch` prepared the supervisor. With that supervisor, `mise exec -- env KURU_TEST_SUPERVISOR_PREPARED=1 cargo test --locked --all-features -p kuru-memory --lib -- <focused filters> --test-threads=1` passed 41 tests in 166.82 seconds. Ten additional filters against the same compiled test binary passed in 37.95 seconds. Both records refer to the same shared verification run as `carry-verified-store-state`.

- Interrupted startup lock transfer, deliberately poisoned progress state, rejected publication, cancelled cold startup and template copy, owner retirement, closed-pool renewal and independent clients electing one owner all passed.
- The outcome wait followed the original worker. Lost replies were reconciled through the existing receipt tests. The real backup staged and published once. Protocol and operation pins passed unchanged.
- Production-only `cargo check -p kuru-memory --no-default-features --lib --locked`, strict production Clippy with all six panic lints, and package lint and typecheck passed through mise. The malformed-state helper is present only in the test and test-support builds.

`mise run format:code`, `mise run cospec:managed:check` and `git diff --check` passed on the retained worktree. The scoped macOS build and supervisor checks above ran on 24 December. Build outputs from that session had been removed when work resumed on 26 December. Windows-target lint is grouped with the remaining panic audit and native Windows behavior still belongs to CI. No Windows runtime or complete workspace coverage result is implied.
