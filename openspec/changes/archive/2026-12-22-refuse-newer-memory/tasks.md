# Tasks

## 1. Reproduce and refuse

- [x] 1.1 Drive a built CLI against a store one version ahead and confirm the diagnostic regression fails before the fix and passes after it.
- [x] 1.2 Introduce a shared newer-schema condition for project and usage versions and verify refusal preserves branch heads and working data.

## 2. Carry the condition through admission

- [x] 2.1 Preserve the refusal across the checked service, backup and CLI boundaries. Test service admission, backup restoration and unrelated errors.
- [x] 2.2 Document the recovery advice, run the relevant migration suite and verify docs, formatting and lint.
