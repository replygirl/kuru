# Tasks

## 1. Capture delegated work

- [x] 1.1 Introduce checked, project-scoped worker identity and origin metadata with a bounded private writer. Verify malformed scope, duplicate start, invalid entries and final settlement.
- [x] 1.2 Use the existing atomic session checkpoint and checked message pages. Verify a revision-pinned reader over further writes and failures with the actual private service.

## 2. Verify ownership and lifecycle

- [x] 2.1 Demonstrate preserved original records, excluded public and actor reads, session fork and removal behavior, reopen and explicit project purge with managed memory.
- [x] 2.2 Document private worker storage and retention in the memory guide. Check the relevant tests, native and Windows-target lint, formatting, repository checks, documentation and specs.
