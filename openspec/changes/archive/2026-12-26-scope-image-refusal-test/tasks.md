# Tasks

## 1. Test the existing behavior

- [x] 1.1 Enclose the complete test body in `runtime_tests.rs` and run both the scope audit and the image refusal scenario.
- [x] 1.2 Check both Linux step limits by name in `release_workflow.rs` and run the native workflow partition test.
- [x] 1.3 Match the image path cursor in the picker and check insertion, rejection, scaling, removal and submission against a local issuer.

## Observed checks

The integrated macOS run passed the closing-scope audit, the local refusal and retry case, and all three account image fixtures using synthetic credentials. The focused native partition workflow contract passed against this change. The Windows trace showed the image picker with an empty path. Its ConPTY check now follows that path cursor, with native confirmation in CI.
