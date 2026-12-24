# Proposal

## Why

Choosing who speaks also determines who can act on a workspace today.
An equal part with the relevant evidence should be able to perform an
authorized action directly or pass a task to another peer. A mode needs
to express those choices while the runtime retains all authority over
execution and the limits of a turn.

## What Changes

- Represent order, workspace participation, handoff destinations and
  preferences, result routing, background access and speaker inputs in
  independently selectable, closed data. Reject standing privilege and
  unavailable worker destinations before provider dispatch.
- Offer the same authorized workspace actions to each built-in part.
  Dispatch in deterministic order through existing hook, permission,
  nested instruction, cancellation, accounting and settlement paths.
- Add `peer_work` for explicit in-turn tasks, with a checked recipient,
  bounded follow-on work and a mode-selected result destination. Retain
  `peer_send` for ordinary messages and advisory consultation.
- Project a typed movement record without task or result bodies. Preserve
  the true actor and routing evidence on journal replay.
- Update all four built-in turn fixtures, architecture and contributor
  guidance. Preserve the approved activation and role behavior.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `mode-policy-contract` — closed flow declarations for equal participants.
- `mode-policy-dispatch` — declared order, shared tools, peers and results.
- `typed-runtime-events` — bounded work movement and sender evidence.

## Impact

`kuru-core` owns declarations and validation. `kuru-runtime` owns dispatch,
turn budgets, routing, tool settlement, projection and persisted replay.
`apps/kuru-tui` consumes the typed events and proves interactive and
headless behavior. Update `docs/architecture.md` and the public framework
and tool documentation. Workspace tool availability during deliberation
and the peer tool schema intentionally change. No new task runner, CLI
flag, worker provider, OS authority, service RPC or database migration.

## Surfaces

- [x] interactive — terminal actor and permission activity, headless denials
- [ ] deploy — no infrastructure or installation change
- [x] integration — provider tool catalog and bounded event projection
- [x] agent-behavior — actor prompts, handoffs, tools and speaker inputs
