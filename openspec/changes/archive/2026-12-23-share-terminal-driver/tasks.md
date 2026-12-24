# Tasks

## 1. Runtime service

- [x] 1.1 Extract typed admission, waiting ownership, execution and session operations shared by both client adapters. Verify with scheduler and lifecycle tests.
- [x] 1.2 Bind the terminal and listener to the selected session with explicit access and checked departure. Verify host rotation and cleanup.

## 2. Terminal client

- [x] 2.1 Connect local prompts, editable drafts, review scope, cancellation and session controls to the shared service. Verify queue and command handling.
- [x] 2.2 Show attachment controls and shared waiting order. Exercise the real terminal and scripted client together, including detachment.

## 3. Compatibility

- [x] 3.1 Document operator behavior, run existing control and PTY regressions, static checks and docs checks, and record platform limits.
