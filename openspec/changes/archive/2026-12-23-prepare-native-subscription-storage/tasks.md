# Tasks

## 1. Define the native scope

- [x] 1.1 Add a distinct fixed subscription credential service with exact identity checks and typed locked, denied, unavailable and absent capability results. Check the exact service binding, application isolation and OS error translation.
- [x] 1.2 Exercise refusal and cleanup with isolated keys and check that neighboring services remain independent. Use a synthetic enabled control, mismatch and stale-delete case.

## 2. Reuse checked manifests

- [x] 2.1 Share the connector's bounded chunk lifecycle, retaining old MCP byte compatibility, account derivation and size constraints. Run the existing MCP codec and interrupted generation tests against the shared implementation.
- [x] 2.2 Prove support for every admitted subscription token shape, and check interrupted or incomplete generation handling without exposing secret values. Test maximum escaped fields, a changing manifest and missing pieces on the read-only path.

## 3. Verify

- [x] 3.1 Run targeted platform and connector behavior, lint, type, repository, docs and managed checks. Keep native evidence and cross-target compilation distinct.
