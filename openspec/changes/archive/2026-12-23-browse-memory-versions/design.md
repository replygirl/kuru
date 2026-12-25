# Design

## Context

The runtime validates per-part access and the storage owner holds the exact immutable comparison, origin and confirmation proofs. The private inspection panel already transports typed requests separately from text sent through the composer.

## Goals / Non-Goals

Make the full operator journey accessible from one terminal command without moving evidence into model context. Preserve the direct writer report and CLI syntax. Keep unrelated approvals, search, actor behavior and candidate decisions outside this view.

## Decisions

- Reuse the inspection panel and its typed request path. Converting selections to slash arguments could disclose private addresses or invite unintended parsing. Keep the default comparison against the listed head and support pinning a different starting revision.
- Keep the selected pair with the row. A removed record has its origin on the earlier side. Show context summaries separately. A retained candidate carries its exact branch, base and head and can never lead to a revert.
- Start a preview only for a current-mode part and a displayed live endpoint. Recheck the displayed revision, runtime state and complete owner proof. Recomputing against a silently refreshed head could remove work the person has not seen.
- Use independent row choices and a separate final key, matching existing review patterns. One toggle for all later records would lose explicit consent to each removal. Show the resulting revision and each decision privately.

## Risks / Trade-offs

A large comparison may obscure omissions. State display limits and preserve the CLI path for earlier history or narrower results. A failed read or uncertain mutation could invite replay. Give a clear recovery path and no automatic retry. Render stored text only in the selected private document and keep crowded frames navigable.

## Operational surface

The terminal owns navigation, rendering and keys. Existing checked history APIs own data selection and writes. The interactive command needs no new configuration or external protocol. Use native terminal fixtures, completed frames and a real isolated store to verify controls, stale endpoints and retained data.
