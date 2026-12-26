# Tasks

## 1. Prepare and isolate the test credential

- [x] 1.1 On a local proof branch, apply the exact `tests/embedded_runtime.rs` change from #371 and the Cargo test profiles from #395. Keep that preparation out of the fixture commit.
- [x] 1.2 Add a dedicated credential service for support builds in `kuru-platform/src/secret.rs` and test-only enrollment in `kuru-memory/src/sealing/` through the installed TUI executable. Exercise refusal on stale generation and exact cleanup.

## 2. Verify packaged behavior

- [x] 2.1 Preserve both unsealed cold runs in `tests/embedded_runtime.rs`. Exercise offline sealed startup, two concurrently admitted sessions, owner retirement, checked replacement and the same search with the new executable.
- [x] 2.2 Require this native case during ordinary CI. Keep staged release acceptance unchanged and document explicit local opt-in for a desktop credential store in `docs/development.md`.

## 3. Record evidence

- [x] 3.1 Run the installed fixture, static, repository, documentation and Cospec gates. Distinguish native results from target lint and name unrun checks.

## Verification

- The isolated proof branch applied only main's #371 packaging input fix and #395 Cargo test profiles as `826fde10a715bd0f06d00df3367fb55e26bd1e44` over `13241e8d77fe0e8fbf474280f2fd3ec23de51bfa`. The full `embedded_runtime.rs` file before the fixture change and the profile definitions matched `84730767`. This preparation is deliberately separate from the fixture commit.
- On macOS ARM, the initial run reported unavailable native storage when the fixture set a fictional HOME. Two isolated enrollment probes reproduced the failure and confirmed that keeping HOME absent retains access to the fixture service. All XDG, Kuru data, cache, configuration and project paths remain private to the fixture.
- Both local runs used `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1` with the workspace test profile optimizations unchanged.
- `KURU_TEST_NATIVE_MEMORY=1 mise run //apps/kuru-tui:test:embedded-runtime` then passed all nine cases (0 failed, 0 ignored, 90.68 seconds) with a real synthetic fixture in the macOS login keychain. The direct and updated cold starts measured 13,025 and 13,207 ms. The packaged input used 128,096,712 of 134,217,728 allowed bytes. Both unsealed offline first launches completed. The protected run rejected a wrong cleanup receipt, admitted a second writer during the first turn, read the sealed session, retired the owner, replaced the installed program and found the same session through a fresh keychain unlock. It rejected stale-generation deletion, then removed the exact generated entry and proved absence.
- The unchanged local invocation `mise run //apps/kuru-tui:test:embedded-runtime` also passed all 9 checks in 70.79 seconds. It exercised the direct and updated unsealed stores and the selection predicate. No native-key fixture ran on that path.
- The synthetic platform check `memory_and_mcp_use_distinct_services_and_reject_each_others_envelope` passed, including both directions of fixture record rejection. `mise exec -- cargo check --locked -p kuru` passed for an ordinary build without test support.
- Native Linux x86-64, Windows x86-64 and Windows ARM64 real credential acceptance remains for CI. The prebuilt Linux ARM64 and release acceptance runs retain the existing prebuilt-binary route. No live provider, staged release, installation on a user path or publication was attempted. Combined coverage remains in CI.
- Package lint, Windows-target lint and type checks passed for the platform, memory and terminal. Repository checks, formatting, the docs build and link checks, and the managed Cospec drift check also passed. Windows-target lint here is compilation evidence only.
