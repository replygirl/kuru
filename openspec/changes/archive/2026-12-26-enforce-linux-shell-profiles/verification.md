## 1. Kernel enforcement [critical]

- [~] 1.1 @runtime (agent) Run Linux x86-64 shell and descendant fixtures on the product policy -> defer: the current Linux dispatcher and changed fixture require the native x86-64 job. The earlier kernel-only result is recorded separately below.
- [~] 1.2 @runtime (agent) Run the same Linux Arm64 fixtures -> defer: the product entry needs the hosted Ubuntu Arm64 process-group run. The previous kernel-only results are recorded below.
- [~] 1.3 @regression (agent) Exercise changed directory identity, unsupported hosts and missing early dispatch -> defer: the fixture now checks both retained directory identities and the missing early registration. Both Linux targets compile on this Mac. Runtime assertions require native Linux.

## 2. Application lifecycle [critical]

- [~] 2.1 @e2e (agent) Exercise direct, foreground and background Linux paths with isolated state -> defer: the Linux-only process and application paths require native CI. Shared macOS verification can confirm the common launcher contracts only.
- [x] 2.2 @integration (agent) Check native host behavior, the embedding example and unrestricted execution -> Ordinary runtime dispatch and existing unrestricted behavior remain usable.
- [x] 2.3 @integration (agent) Run scoped package lint, target checks, repository gates and documentation -> Supported target code compiles and no new local claims substitute for native runs.

## Existing native evidence and scope

[Linux x86-64 platform job 159345324885](https://github.com/replygirl/kuru/actions/runs/51557725458/job/159345324885) and native Arm64 jobs [160104609410](https://github.com/replygirl/kuru/actions/runs/51781913988/job/160104609410) and [160150752499](https://github.com/replygirl/kuru/actions/runs/51803133967/job/160150752499) passed all four earlier kernel proof cases. Those jobs observed ordinary file effects, protected path and network refusals in descendants, the thread restriction and owner cleanup. The hosted Arm64 task uses all platform features and the Unix process-group integration target. The current fixture enters the product dispatcher and additionally checks a missing registration, a replaced workspace and a replaced private-state directory. Both its native runs remain separate from this earlier proof.

## Local checks

- On macOS Arm64, the shell and process fixture compiled for both Linux targets under `mise exec -- cargo clippy --locked -p kuru-platform --features linux-shell,test-support --all-targets --target x86_64-unknown-linux-gnu --target aarch64-unknown-linux-gnu -- -D warnings`. This includes the thread refusal probe in the combined fixture dispatcher. The all-feature cross-check stopped in the unrelated audio C dependency because this Mac lacks `aarch64-linux-gnu-gcc`.
- `mise run format:code ::: //apps/kuru-docs:format:check` passed after formatting the platform manifest.
- The host package imported the checked local Dolt archive offline. `mise run //packages/kuru-memory:prefetch` prepared the private supervisor. `mise exec -- cargo test --locked --all-features -p kuru-platform --test macos_confinement -- --test-threads=1` passed all three native macOS cases. They exercised stock command execution, local endpoint refusals, path reservations and process group retention. `mise run cospec:managed:check` found no drift.

- The initial all-features SDK sample failed to compile with E0275 at `runtime.spawn` when the compiler followed the session's nested rollback and migration futures to prove `Send`. The SDK now checks that bound once in `Prepared::open` and erases the private launch future. No application recursion setting changed. The independent sample compiled, completed the SDK's three lifecycle checks and handled real driver cancellation and resumption with the ordinary compiler limit.
- On macOS Arm64, `mise exec -- env KURU_TEST_SUPERVISOR_PREPARED=1 cargo test -p kuru --locked --all-features --test cli --test terminal -- shell_profile_ rust_host_ restricted_background_shell shell_jobs_stay_ --test-threads=1` passed all five CLI and five terminal cases in 20.34 and 27.35 seconds. Direct calls refused unavailable authority and protected the selected isolated account directory. Real terminal sessions showed a local job and its descendants could read ordinary data but could not expose or modify either protected fixture. Only workspace-write created the intended workspace file. Both jobs stopped on command. Existing unrestricted-job behavior, a managed selection, a declined retry, a cancelled review after a partial write, and an explicit one-time retry also passed.

- Scoped host checks passed with `mise exec -- cargo clippy --locked -p kuru-platform -p kuru-connectors -p kuru --all-features --all-targets -- -D warnings` and the corresponding `cargo check`. The shell-specific two-target Linux Clippy command passed again on the final tree. `mise run format:code`, `mise run lint:tooling ::: docs:check` and `git diff --check` passed, including the public site build, local links and anchors. The packaged install and update fixture now exercises the same restrictions on Linux. Its actual installation runs remain with native CI.
