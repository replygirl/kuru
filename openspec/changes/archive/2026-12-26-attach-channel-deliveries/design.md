# Design

## Context

The existing receiver opens a checked workspace before claiming a session. A terminal or control host already owns a private endpoint and retains the harness, including session grants. Ordinary attachments observe public history and may be delegated privileges by the person. Neither privilege belongs to a gateway.

## Goals / Non-Goals

Reuse that endpoint, active driver, journal and single review loop. Keep ordinary control clients, credentials, public protocol and the delivery window compatible. Never redirect a binding to make work fit. Scheduling, authentication changes at platform services and new launch flags are outside this change.

## Decisions

- Select a restricted exchange during the local challenge and proof, before a stdio relay forwards any bytes. A normal RPC would expose a way to claim channel identity. A separate listener would duplicate native lifecycle and authentication.
- Reopen the selected profile’s checked access book at the driver. Compare the binding, session, recipient, reviewed workspace and permission context. Admit only one idle delivery and reserve the receipt at the owner. A busy session cannot defer a previously approved event into a different context.
- Use the existing turn inbox and a dedicated restricted reviewer. Keep ordinary clients out of channel questions and the gateway out of public history. Carry only bounded input, once-only decisions and a checked result. Dropping the delivery cancels outstanding work.
- Reuse the owner's permission service for their own turns. Supply a fresh guest tool host under identical project policy and restore the owner's state on every return. Global permission switches could accidentally share session grants or affect a pre-existing job.
- For a repeated delivery, resolve only the existing exact journal result. An absent or uncertain receipt can never justify a retry.

## Risks / Trade-offs

- [Revocation during handoff] → Recheck the exact binding and reviewer near use, and stop after any unexplained loss of authority.
- [Duplicate work after interrupted delivery] → Reserve once, forbid automatic fallback and keep the same checked identity through settlement.
- [Slow peer] → Bound frame and media sizes, existing native reads and writes, and the number of connections. Keep human decision time independent from handshake time.

## Operational surface

Document idle-session behavior, private review routing, recovery and the busy response. Check a real local session with an isolated gateway alongside the ordinary terminal or host and the existing speech or attachment fixture.

## Integration contract

The authenticated exchange is private to Kuru and uses the selected user's endpoint. Public control clients cannot select that mode or learn an authorization secret. An older or unavailable driver refuses the handoff. No database migration or new deployment service.

## Agent behavior

Channel text remains user data. Remote requests do not exercise local commands, personal authority for another sender, persistent approval or new instruction trust. Ordinary peer selection and budgets are unchanged.
