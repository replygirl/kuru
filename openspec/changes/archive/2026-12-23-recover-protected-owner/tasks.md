# Tasks

## 1. Select project protection

- [x] 1.1 Expose a redacted recovery input and an explicit new-project policy at the project boundary. Exercise first-use refusal, an existing plaintext project and debug output.
- [x] 1.2 Authenticate supplied recovery against the exact live project instance. Verify refusal of a wrong key, replacement or plaintext target without disrupting another client.

## 2. Carry the private startup decision

- [x] 2.1 Deliver a fixed-size recovery input over the existing lifetime pipe before owner startup, preserving the ordinary no-data case. Exercise truncation, cancellation, departure and cold restart.
- [x] 2.2 Correlate a typed startup refusal with the elected starter and keep it outside ordinary readiness activity. Exercise refusal, stale tags and malformed records.

## 3. Verify and explain

- [x] 3.1 Document the private startup and recovery boundary.
- [x] 3.2 Record scoped functional, static and documentation checks and any unrun platform evidence.
