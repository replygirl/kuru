# Verification

## 1. Protected objects [critical]

- [x] 1.1 @regression (agent) Rename an ordinary directory containing a protected entry through the checked move -> before the guard the real directory moved. The corrected move left the original file intact and succeeded when the protected name was replaced with an ordinary one.
- [x] 1.2 @integration (agent) Exercise alias and traversal limits in the checked move -> the symbolic link, hard link, exhausted entry budget and excessive depth all refused with the source in place.
- [~] 1.3 @e2e (agent) Run the Linux shell with separate creation masks and protected names in both writable trees -> defer: this macOS host requires native Linux CI to run the launcher. The new fixture checks parent and subshell masks, ordinary moves, hidden descendants and protected instructions in each root.

## 2. Responsiveness and lifetime

- [x] 2.1 @integration (agent) Exercise pending connection readiness beside a waiting descriptor -> the listener and second socket were ready while the first remained blocked. Draining that peer made the first ready. A local TCP connection completed with the original flags, and the pending limit left nonblocking calls independent.
- [~] 2.2 @e2e (agent) Run a reparented Linux child under a still-running shell -> defer: the child subreaper and Yama checks need native Linux CI. The fixture checks adoption, ordinary and guarded reads and continued execution of the shell after the adopted child exits.
- [x] 2.3 @integration (agent) Compile the native production and fixture paths and check the guides -> Clippy passed on both Linux targets and the macOS host. Documentation, links, formatting, repository checks and managed-file checks passed.

## Local evidence

Checks ran on macOS Arm64 in an isolated worktree with one low-priority Cargo job and one test thread. No external socket, credential store or live provider was used.

- `mise exec -- cargo test --locked --offline -p kuru-platform --lib --features linux-shell,test-support -- rename::tests::` failed before the change with `protected subtree was moved`. The same command passed both cases after the fix.
- `mise exec -- cargo test --locked --offline -p kuru-platform --lib --features linux-shell,test-support -- --test-threads=1 rename::tests:: mask::tests:: connections::tests:: handoff::tests::` passed all eight cases. These checks exercise real filesystem moves and descriptor readiness on the host, parsing of procfs masks, and isolation of the default and selected profile trees. The local TCP test calls the lower-level descriptor routine directly. The restricted production path still filters destinations first.
- `mise exec -- cargo clippy --offline --locked -p kuru-platform --features linux-shell --lib --target x86_64-unknown-linux-gnu --target aarch64-unknown-linux-gnu -- -D warnings` passed. Both targets also passed with `--features linux-shell,test-support --all-targets`, including the Linux process group tests and fixture. The first cross-check caught a missing descriptor trait import, restored before rerunning. These checks compile the native code and cannot establish kernel behavior.
- `mise exec -- cargo clippy --offline --locked -p kuru-platform --features linux-shell,test-support --all-targets -- -D warnings` passed on macOS.
- `mise run docs:check` passed formatting, lint, the public site build and link and content checks.
- `mise run format:code ::: lint:tooling ::: cospec:managed:check` passed, including the repository invariants and the managed file check.

Native Linux CI should run `mise run //packages/kuru-platform:test:launch-proof` as an ordinary user. Both new cases require a working restricted launcher. The orphan case observes reparenting directly even on hosts without an active Yama policy.
