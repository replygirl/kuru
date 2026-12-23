# Design

## Context

The turn already waits for actor requests separately from the serial
settlement of their calls. Speaking supports ordered read batches, hook
rewrites, instruction review, permission prompts, progress, receipts and
cancellation. Deliberation has a smaller cognitive-only loop. A change
of speaker can rebuild the speaking request after a current state report.

## Goals / Non-Goals

Preserve one point of authority and one attribution chain for all actions.
Keep declaration data independent of execution. Background command execution,
worker adapters, mode loading and framework-specific defaults stay outside
this change. The policy can describe future destinations without enabling
them today.

## Decisions

- Group closed, independently serializable choices in the profile beside
  activation. A general rule interpreter would complicate validation and
  invite execution authority into core. Use defaults for ordinary built-in
  turns and reject any attempt to assign standing privilege before use.
- Collect the turn tool catalog once and feed existing admission, execution
  and settlement code the actual caller, phase, offered tools and shared
  state. Duplicating the speaking loop for each phase would make it easy
  for deny precedence, nested review or accounting to diverge. Preserve
  ordered batching of independent reads and serialized mutation.
- Keep advisory messages distinct from explicit jobs. A `peer_work` call
  names an active peer and text. Keep incomplete continuations as data
  while another actor works. Recursive provider calls under held permits
  can deadlock at concurrency one. Every handoff consumes the same tool
  budget and no actor owns a child budget or process.
- Route a result to the requesting actor or a mode-selected speaking
  identity. Rebuild requests from authenticated senders and permitted
  contributions, retaining private receipts solely in the originating
  context. Cloning the request of the last actor would share its history.
- An alternate order can choose from eligible recipients directly.
  Treating those recipients as authors of invented drafts would also
  manufacture activation evidence. Validate the current roster, precedence
  and fresh evidence independently of drafting.
- Use the completed journal's existing projected events. A separate mutable
  work ledger would add a second recovery path. Real effects continue to
  use checked tool evidence, and completed retry never replays work.

## Risks / Trade-offs

- [Unbounded work chains] → Count each accepted task and subsequent tool
  against the single turn budget. Check cancellation before dispatch.
- [Loss of caller attribution] → Resolve sender from the active actor and
  verify recipients and draft bytes. Wire records carry routing, without
  the task or result body.
- [Tool costs] → Reuse the captured catalog and keep the ordinary turn's
  provider count. Exercise the default and alternate order in scripted tests.
- [Stale context after passing] → Rebuild the request and explicit input
  set on each change. Exercise two turns and the activation suite.

## Integration contract

`peer_work` is a native cognitive tool. Its provider schema is closed and
the runtime validates the live edge again after hooks. No task text enters
the activity label or headless output. A typed movement names the sender,
recipient and disposition in the existing bounded event envelope. Gate
invariants remain in `typed-runtime-events` and `mode-policy-dispatch`.

## Operational surface

No new terminal control, external destination, service or installer.
Approval prompts retain the exact grant scope. Tool cards identify the
current actor and its tool. Existing cancellation, recovery and audit
surfaces apply to every participating actor. Review on a real PTY and with headless denials.
