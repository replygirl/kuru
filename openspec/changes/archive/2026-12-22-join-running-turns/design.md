# Design

## Context

The terminal already owns saved drafts and session-specific review channels.
The runtime chooses each batch from existing pending recipients. A public
node can already contain an interruption marker from a safe, earlier attempt.

## Goals / Non-Goals

Keep authority at the existing request and checkpoint boundaries. Preserve
direct shell and slash command handling. This change does not accept additions
through a second client or modify the framework-specific roles.

## Decisions

- Attach a small shared inbox only to the active interactive prompt. Copy
  candidate text out before asynchronous checks and claim the still-wanted
  entries just for checkpointing. Holding a lock through a hook would block
  editing and cancellation. Keep a draft in the terminal until a recorded
  outcome disposes of it. A denied correction returns to the composer with
  the original bytes and paste metadata while the turn continues.
- Inspect the requests already scheduled. Let the flow narrow that set and
  enforce visibility before appending checked messages. Restarting selection
  could add actors or reset budgets. Reuse the original pre-turn rule and the
  operation's hook budget.
- Use a tagged public record v2 only on the first addition. Store an envelope
  in the existing terminal list column with additions and terminal messages
  kept distinct. An older reader rejects both the tag and the changed payload.
  Appending user rows into the v1 terminal list would violate its role and
  settlement rules. A single optional group keeps ordinary records compact
  and stores the position after any older interruption marker once.
- Write the original public text, raw history, composer history and any private
  projection values in the same session checkpoint. A separate prompt write
  could leave visible input absent from retry. Check the pending identity and
  prior count so the same addition cannot be applied twice. The terminal
  reads exact bytes from the checked receipt and public page. Trace events
  withhold oversized, control-bearing or sensitive text as a whole so
  projection remains stable on retry.

## Risks / Trade-offs

- [Lost acknowledgement] → Reconcile exact pending evidence and prevent
  automatic resubmission on an ambiguous outcome.
- [Growth or hot-path cost] → Bound accepted and waiting input. Avoid extra
  storage calls and provider work on turns without additions.
- [Private text in provider context] → Apply existing visibility, use only
  effective rewritten inputs and fail closed on missing rewrite evidence.

## Operational surface

Keep native input and rendering inside the existing event loop. No new worker,
release step, provider route or dependency is required.

## Integration contract

The memory service advances from 2.4 to 2.5 through its checked wire pin.
Existing public nodes remain readable without migration. A v2 node keeps the
same session and predecessor identity through settlement and export.
