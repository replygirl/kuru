# Proposal

## Why

A mode may need only a few voices to work on a turn, while keeping every
other identity and its memory available. Asking the full pool before
choosing a speaker can waste work, and a less expensive drafting model
should be usable without also moving the final answer onto it.

## What Changes

- Resolve all, a bounded shortlist or facing-only work from a mode's flow.
  A declaration may switch on a recorded session usage threshold or saved
  project pair. Keep today's built-in requests and selection rules.
- Check deterministic participation before dispatch. Track skipped turns,
  admit declared late joins from real mail or activated relationships,
  and keep accepted mail when no call is due. Apply whole-turn bounds
  to explicit peer work. Charge consultation separately.
- Select and bound contributions within work, peering and visibility
  rules. Preserve sender evidence and respect anonymous delivery.
- Add an optional Codex deliberation model and effort. Share part
  precedence, managed checks, context accounting, cache identity and
  pricing with the existing request path. Keep compaction independent.
- Explain participation through runtime events and terminal activity,
  and show the configured tier with the current choices in `/cost`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mode-policy-contract` — independent participation and sharing declarations.
- `mode-policy-dispatch` — deterministic selection, limited joins, sender evidence and retained mail.
- `configuration-schema` — optional Codex drafting model and effort.
- `context-usage-accounting` — per-phase facts including nested compaction.
- `chat-harness` — participation status, phase choices and refusal handling.

## Impact

Changes the core configuration and mode declarations, runtime dispatch,
session record and actor request preparation, terminal activity and cost,
schema, docs and fixtures. Optional session data defaults empty on old
sessions. The existing invocation ledger and event envelope remain in use.
No new provider, credential, database migration, service operation, dependency,
shipping mode or privileged actor.

## Surfaces

- [x] interactive — terminal activity and `/cost`
- [ ] deploy — no deployment change
- [x] integration — configuration schema, provider requests and recorded facts
- [x] agent-behavior — participation, phase selection and contribution sharing
