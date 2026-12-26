# Tasks

## 1. Open authenticated fixture values at the owner

- [x] 1.1 Share a test-only codec in `store/search/tests/sealed.rs` with `store/search/tests.rs`. Check wrong key, location, altered value and matching plain and opened hits.

## 2. Exercise native history and recovery

- [x] 2.1 Use authenticated fixture values in `store/search/tests/sealed.rs`. Check a private message, candidate note and state before and after real promotion and on a historical cut.
- [x] 2.2 Verify the native image and a remapped restore. Reopen retained words, scan closed files for plaintext and run the package gates.

## Evidence

On macOS 13 focused memory tests passed using the prepared supervisor, including the two fixture cases. The latter exercised authenticated values, promotion, pending work, a historical read, native image verification, a remapped restore and a plaintext marker scan of closed files. No account or native secret store was used. This fixture leaves the production store format unchanged.

Memory host and Windows-target lint, typecheck, workspace formatting, repository checks and managed Cospec checks passed. The fixture has no public documentation change. Linux and Windows native execution and combined coverage are reserved for CI. Production provisioning and recovery are outside this test change.
