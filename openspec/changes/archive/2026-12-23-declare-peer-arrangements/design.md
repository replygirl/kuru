# Design

## Context

The runtime already selects a bounded set of peers, records failed drafts,
checks active relationship edges and combines current reports with optional
history. The same session checkpoint settles the speaker and the answer.
Policy inputs have no tool, storage or provider authority.

## Goals / Non-Goals

Build on those decisions while keeping the default path empty. Keep role
meaning, relationship kinds, diagnosis, personal profiles and any assignment
of these rules to real frameworks outside this change.

## Decisions

- Resolve typed `layout.*` statements against stable unit identities. Use
  named regions to group those identities in an order or in directed links.
  An extra roster would go stale on a live membership change.
- Narrow ordinary recruitment before spending a shortlist place. An empty
  or failed opportunity can move to the next tier through the existing
  deliberation loop and its participation, round and request budgets.
  Avoid speculative parallel drafts from all lower ranks. The return rule
  operates between turns. Direct targets and active focus stay explicit.
- Check directed boundaries at the same delivery points as containment
  and relationship rules. Resolve changes from recorded reports, once at
  answer settlement. Store only bounded progress with the mode-specific
  session checkpoint so another process or an exact retry cannot apply a
  change to a different link.
- Apply coupling in one simultaneous pass from current activation before
  combining optional prior weight. Do not iterate to a fixed point because
  mutual rules can oscillate. Outside parties use explicit conversation
  input and the recorded speaker of a completed response. Store no new
  profile of a person and inspect no words to infer intent.
- Expose bounded, typed observations through the event projections. Raw
  rule payloads, reports and messages do not belong on that surface.

## Risks / Trade-offs

- [A delayed fallback exceeds capacity] → Respect the ordinary work limits
  and exercise their refusal paths in the scripted provider.
- [Additional authority across a region] → A link can only narrow existing
  permissions. Check reversals, active edges and source withholding.
- [Untrusted state or old mode] → Bind saved changes to the declaration,
  reject invalid state and exercise reopening and retry.
- [Ordinary cost] → Skip arrangement work for unconfigured choices.
  Confirm existing selection, activation and membership behavior.
- [Dispatch stack] → In the focused run a relationship report overflowed
  the default test worker's stack after an earlier response. Pinning the
  admitted future before wrapping it in tracing still overflowed. A single
  heap allocation per nonempty batch keeps the hook, tool and receipt
  future out of each enclosing phase. This preserves ordinary no-tool turns
  and the default stack, and the original case passes.

## Operational surface

All decisions stay local to the current runtime and checked session. No
server, network, deployment, external model, native service or architecture
dependency is added. Portable fixture checks run against isolated local
stores. The terminal uses its existing activity and trace rendering.
