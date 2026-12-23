# Tasks

## 1. Separate authority from transfer progress

- [x] 1.1 Reproduce authorization and rotating-token deadline loss with isolated HTTP and callback fixtures.
- [x] 1.2 Bound the wait for matching authorization and each admitted transfer separately. Preserve device pacing and explicit expiry.
- [x] 1.3 Preserve the absolute refresh-send allowance while allowing its owned response and publication to complete.
- [x] 1.4 Document retained waits at their definitions and verify the authentication, cancellation, handoff, fixture and spec contracts.
