# Tasks

## 1. Storage and authority

- [x] 1.1 Add a shared report codec, typed timeline pages and atomic state-plus-report checkpoints. Verify exact attribution, old values, bounded reads and retained history against managed Dolt.
- [x] 1.2 Add a receipt-backed single-report forget and pin the private operation. Verify foreign, stale, current and last-row cases and recheck the wire pin without recording.

## 2. Runtime and policy

- [x] 2.1 Connect state reporting and exact recovery. Exercise repeated reports, lost replies and fresh sessions with a real owner.
- [x] 2.2 Add explicit actor visibility and recent-report activation choices. Verify withheld context, bounded prompts, completed evidence and the built-in selection goldens.

## 3. Inspection and compatibility

- [x] 3.1 Expose CLI and terminal inspection and explicit CLI removal. Exercise the command line and real terminal review at practical widths.
- [x] 3.2 Document retention, permissions, selection and forgetting. Verify upgrade compatibility, export, backup, purge and scoped repository, static and documentation checks.
