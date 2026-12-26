# Design

## Context

The profile is the sole issuer of namespace grants. Actors read a bounded note window and may see references for revising selected notes. The person can inspect and edit the same rows by sequence, including for inactive peers. A layout move changes the physical namespace without changing the logical address. A dream may change a developmental stage only through its selected candidate.

## Goals / Non-Goals

Keep the grant as the outer check and the captured item and present state as inputs to one deterministic selection. Preserve typed payloads, private corrections and existing recovery. No default item semantics for built-ins. No background scans, model classification, independent index or new note command.

## Decisions

- Use a nullable `messages.item_origin` on project schema 12. The sequence, selected scope, actor and mode retain the association through layout moves. A separate key per note would require extra lookups, atomic cross-row cleanup and special handling on restore. A wrapper around the stored content would compete with the typed note codec. The v11 migration leaves earlier text and prior commits untouched.
- Let an owner opt into a declared kind on `remember`. Record only typed creation facts needed to match state and inputs. The runtime supplies the origin. A part cannot supply a private source, a fabricated owner, a stamp or a disguise. Ignore elapsed time. Derive the current result from the immutable stamp, the checked condition snapshot, active units and selected development stages. Persisting a second mutable cache would make it possible for undo and replay to disagree.
- Limit selection to the authorized notes grant. Read bounded candidate metadata and rank eligible rows by influence then sequence, retaining the original sixteen-note context bound. An unseen item can weight another already eligible kind held by the same unit without contributing a word. Hidden rows supply no omission evidence, prompts or revision handles. A filter after prompt assembly would retain hidden counts, content and references.
- Report compact typed decisions in person-facing events and expose the origin through the existing notes route. Keep logs, conversation projections and ordinary tool history free of the typed note body. Reuse conditional revisions, explicit deletion and candidate ownership.

## Risks / Trade-offs

- [Compatible storage] → Validate the new column and migration receipt, preserve old views and refuse an older writer before mutation. The added cost is one schema step per active project.
- [Unbounded candidate work] → Limit metadata selection and author declarations. Preserve the normal recent window for untyped notes. Document the recall bound so omission is distinguishable from deletion.
- [Stale actor authority] → Reuse the request snapshot for selection and writes. A prior reference cannot revise a now-hidden item. Unknown declarations withhold the row. Missing outer authority prevents a note lookup.
- [Private clues] → Do not include hidden counts or missing placeholders. Keep side data outside actor-visible text, suppress private payloads in logs and verify actual requests, including after reopen.

## Operational surface

No new switches or launch setup. Use existing `/notes` and `kuru memory notes` to inspect the original durable wording. A synthetic mode adds its declared item options to `remember` for an eligible owner. User edits retain the association, and explicit forgetting removes it from the live row. Document what the user can inspect, what reaches a request and the effect of a stage undo.

## Integration contract

kuru-memory owns the project branch migration and both ends of the local view protocol. Advance the matching service contract to 2.18. The per-item row uses the existing `MessageId` with the checked history scope, mode, owner and signed sequence. Read class and creation facts from the selected notes row, with SQL NULL for legacy text. Exercise a prepared verified Dolt through an isolated service, previous-schema rows, an old writer and changed layout. Keep the independent accounting schema at version 4.
