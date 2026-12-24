# Tasks

## 1. Test support

- [x] 1.1 Compare outer future sizes in `kuru-memory/src/test_support/closing.rs` and check real-store cleanup after success, early return and panic.
- [x] 1.2 Run `mode_memory_tests/wording.rs`, `tests/relationships.rs` and `tests/relationships/inspection.rs` on the default stack and remove their redundant local workarounds.
- [x] 1.3 Verify the async scope checks, formatting, host and Windows-target lint, typechecks, strict validation and managed files.


## Verification

Nine memory checks passed. The 32 KiB test body and a unit body produced equal-sized closing futures. Real temporary stores closed after success, early error and panic, with the original panic resumed. The drop, nesting, supervisor leak, duplicate close and permit checks passed too.

Eighteen runtime checks passed on the default stack. The five-open wording replacement, cue activation with release, and peer formation with a later user activation all ran in their original forms. The neighboring relationship, writer attribution, directed blend, Freudian and async scope checks passed. Each of the three runtime test files matches its version before the local workarounds.

Formatting, host and Windows-target lint and host typechecks passed for the changed packages. Managed files and strict validation checked through the repository tasks. Native Windows execution and coverage remain CI checks.
