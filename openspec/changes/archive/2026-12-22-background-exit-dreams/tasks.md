# Tasks

## 1. Runtime and checked admission

- [x] 1.1 Remove the shutdown dream deadline and cover continuing progress, provider failure, explicit cancellation and cleanup with controlled runtime tests.
- [x] 1.2 Bind the worker to the captured provider, workspace and session using normal exclusive admission. Prove competing session selection and project replacement fail before inference.
- [x] 1.3 Prove that a handoff joins only the captured owner generation and never elects a successor.

## 2. Worker and foreground

- [x] 2.1 Implement private independent launch, worker completion and exact cancellation. Verify completed or cancelled workers release their owned resources and refuse stale requests.
- [x] 2.2 Route eligible normal quit and fresh Run through handoff and restore terminal ownership. Verify real shell prompt visibility, unchanged machine output and cancellation during foreground shutdown.
- [x] 2.3 Document scope, cancellation, recovery and signal behavior. Run package, documentation, format and cospec checks and record local and native evidence before archive.
