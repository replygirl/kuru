# Tasks

## 1. Runtime admission

- [x] 1.1 Install both signal stages, reject incomplete and queued turns during draining, let accepted work settle until explicit cancellation and verify the runtime lifecycle.

## 2. Native server

- [x] 2.1 Announce readiness after signal setup and await harness cleanup on server exit.
- [x] 2.2 Exercise all Unix signals in real idle and busy server processes, cancellation, client refusal and unfinished requests. Keep the Windows interrupt fixture.

## 3. Delivery

- [x] 3.1 Describe shutdown in the protocol guide. Run focused tests, static checks and docs, strictly validate and archive.
