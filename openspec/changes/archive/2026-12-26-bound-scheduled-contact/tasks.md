# Tasks

## 1. Local policy

- [x] 1.1 Bind an opt-in to one disclosed sender and exact session, validate the serialized policy, and exercise the binding, redirect and refusal cases through the access book.
- [x] 1.2 Implement due, cap and off transitions with a supplied clock. Cover per-channel and all-project decisions, elapsed intervals and changes during preparation in the fixture caller.

## 2. Persistent attempts

- [x] 2.1 Require a charged intent before success and retain a checked attempt through publication. Verify recovery after interruption at each boundary and reject mismatched or malformed records.
- [x] 2.2 Document the caller's locking and save order alongside the new API. Prove concurrent wake-ups against a shared fixture store, retained history and the ordinary gateway surface with package tests and static checks. The archive commit follows this one
