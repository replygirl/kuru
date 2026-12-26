# Dependencies

## Blocked by

- [x] `workspace-trust` — checked, workspace-specific user approvals *(archived 2026-09-12)*
- [x] `project-memory-service` — separate checked project service and driver ownership *(archived 2026-09-23)*
- [x] `session-lifecycle-transcript-identity` — project-local session identifiers and forks *(archived 2026-09-25)*
- [x] `workspace-state-overlap` — the retained state exclusion for workspace discovery and tools *(archived 2026-12-06)*
- [x] `manage-chatgpt-in-session` — sign-in and destination consent at each project *(archived 2026-12-22)*
- [x] `evaluate-safety-guarantees` — established disclosure checks *(archived 2026-12-22)*
- [x] `check-personal-memory-scope` — personal identity and store under private data *(archived 2026-12-23)*
- [x] `store-chatgpt-login-natively` — credentials bound to each installation root *(archived 2026-12-23)*
- [x] `share-selected-passages` — confirmation and repeated command must select the same local user *(archived 2026-12-24)*

## Soft-blocked by

None.

## Scope

Reviewed both active proposals and the archived providers. Profile selection applies before session admission. Separate gateway or scheduling features can use the same selected root whenever present. The terminal's conversation profile and the person's recalled facts have separate meanings and remain in that user's scope.
