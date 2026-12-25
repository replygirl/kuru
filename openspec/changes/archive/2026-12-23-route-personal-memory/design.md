# Design

## Context

The workspace and project session already retain the exact data root. Personal storage has a distinct checked identity, service and consent record. Parent input already follows a verified destination through sizing and stream dispatch.

## Goals / Non-Goals

Route only explicitly selected durable records. Keep the existing engine, actor grants and controls. Paired candidate publication, new record kinds, search, visitor authorization and user-authored framework policy are separate work.

## Decisions

- Validate placement in mode resolution. Deriving storage from the project answer would silently move all notes. Verify live principals against declared seeds and canonical membership to prevent accidental identifier reuse.
- Use a grant-bound actor view over the checked personal handle. A second general-purpose store on the actor would expose unrelated identities. Require a personal scope for each targeted write and prohibit fallback to ordinary notes.
- Bind access to a reviewed recipient. Native request retries can outlive a choice, so check the guard after pacing. Do not add per-attempt file checks for ordinary project requests.
- Continue using a distinct receipt in the chosen store. A successful project reconcile cannot prove the outcome of a personal effect.

## Integration contract

The application supplies private approvals for the current project. The runtime retains the selected store and recipient only for authorized work and controls ingress. Connectors know the destination and perform the dispatch check. Memory verifies the selected instance and location and preserves attribution.

## Risks / Trade-offs

- [Risk] A revoked permission might leave already assembled context. → Refuse a stale continuation before the next send.
- [Risk] A damaged optional store could prevent ordinary sessions. → Withhold its rows and prevent writes, including attempts to switch scopes.
- [Risk] A mixed dream could publish only project effects. → Refuse the joint operation until coordinated settlement is available.
