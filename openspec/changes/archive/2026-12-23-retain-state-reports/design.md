# Design

## Context

Each mode owns a versioned current-state key per identity. The message stream already preserves session origin, global sequence, historical lookup and bounded cursors. Its session checkpoint updates state and messages atomically. Selection separately records activation for completed turns.

## Goals / Non-Goals

See the proposal. The timeline records modeled state only. User mood, inferred medical information, old-state reconstruction, personal and ancestor stores, dream consolidation and text search are outside this change.

## Decisions

- Write one typed row in a project and mode namespace derived from the same identity as its current key. Reuse the owner checkpoint, since a second transaction could expose one side after cancellation. A separate table would repeat addressing, remapping and export mechanics.
- Bind forget to a typed owner mutation. Repair the current projection only when forgetting the latest report. A typed empty projection preserves the key's version and prevents a stale writer from mistaking removal for a new key.
- Separate visibility from selection. A named runtime policy may weigh recent evidence alongside a fresh report. Read only a bounded window and consider only completed public turns from this session for that choice. Feeding the last state directly into ordinary selection could let a silent part win on old evidence.
- Extend the existing private review and CLI. A new conversation event would disclose modeled state to the wrong audience.

## Integration contract

The project memory owner authenticates the existing request and view before accepting a report removal. The mutation validates the exact namespace, row and current projection. The same managed receipt path resolves lost replies. Existing message-page scope, historical cursor and refusal behavior apply. Project export, backup, remap and purge retain their existing storage boundaries.

## Operational surface

The person can open a read-only state timeline from the parts and relationships lists or run `kuru memory timeline <identity>`. The CLI can continue an older page. `kuru memory forget <identity> --report <sequence>` is a separate explicit write. No provider or credential interaction is required. A stale or invalid selection fails before publication.

## Risks / Trade-offs

- [Historical exposure] → Check current authority before reading any body and restrict ordinary recall to the acting identity's project and mode.
- [Growing storage] → Retain every report. Bound each page and each context window, accounting for omissions.
- [Selection regression] → Skip historical reads for ordinary built-ins and exercise their golden dispatch fixtures.
- [Torn projections] → Use one owner transaction and typed outcome for each mutation. Refuse mismatched evidence.
