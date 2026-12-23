# Design

## Context

Membership changes, session focus and settled turns already have checked, atomic state updates. The private relationship stream contains both preparatory work and spoken text.

## Goals / Non-Goals

Expose human-readable evidence without changing actor permissions, routing, mode behavior or how relationships form. Leave terminal rendering and dream decisions to their own boundaries.

## Decisions

- Add a unique activity key to the successful update itself. Retain session, admitted turn and proposer at that point. Record the final automatic engagement before focus expiry. Page immutable state under a retained read cut with a dedicated cursor. Surface missing formation only after exhausting the evidence.
- Project memberships from validated stored topology. Resolve relationship rows by canonical ID in the selected logical history or notes stream. Reuse addressable message cursors so later appends cannot reorder earlier pages.
- Keep a small receipt of the exact public text in the completed turn transaction for a relationship speaker. Match session, mode, relationship and digest when considering a plain assistant row. Label this as a text match, since identical private text cannot prove that a particular occurrence was spoken. Never expose raw history blocks, tool bodies, prompts, or unknown roles.

## Risks / Trade-offs

- Previously stored rows lack publication receipts. Keep them inspectable by identity and kind without inferring visibility.
- A clock can change between engagements. Time orders the storage keys with a unique tie breaker. Never infer or display historical dates from their order.
- Aborted or rejected operations must leave no activity. Exercise genuine store failures and reread after closing the original writer.
