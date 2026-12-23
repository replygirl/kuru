# Tasks

## 1. Cover plain Right in the Windows fixture

- [x] 1.1 Match the Right request in `tests/support/accounts.rs` with an unmodified entry in the `tests/support/windows_terminal.rs` key table and keep the shifted control chord.
- [x] 1.2 Verify formatting and Windows compilation. Record the native check separately.

## Local evidence

The account fixture uses an unmodified Right arrow. Its native record now uses virtual key 39 and zero character and control fields. The existing modified chord still carries controls 24. Local formatting and Windows-target Clippy passed. Native console execution needs the Windows PR runner. The original run failed before sending the key.
