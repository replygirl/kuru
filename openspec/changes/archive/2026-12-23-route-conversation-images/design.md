# Design

## Context

The conversation already uses ordered typed blocks, a public turn chain and private actor histories. Their existing limits include a 16 MiB encoded message and a 32 MiB session source page. The connector can measure native visual input separately and verifies the PNG before HTTP.

## Goals / Non-Goals

Keep these limits and the existing replay and disclosure decisions. This slice provides the typed local submission path used by later capture surfaces. It introduces no image asset directory, binary transport, memory schema, remote permission, clipboard access or file read command.

## Decisions

- Use shared immutable storage with ordinary string serialization. Per-recipient deep copies otherwise multiply large payloads. A separate asset store would need a new versioned lifecycle and encryption coverage.
- Require a digest of the ordered prepared blocks for image submissions in turn journal format 3. Leave format 2 text records and event encoding unchanged. Duplicating pixels into journal state would consume its budget and complicate inspection. Resolve a safe local retry against the public primary identity because the raw transcript row ordinal is distinct from the global message sequence.
- Preserve the normal flow's required inputs and selected transcript. Keep image blocks on native provider messages, even when the text of a user prompt is rewritten. Embedding bytes in instruction JSON would consume text context and disclose an encoding to the model.
- Distinguish mandatory media rejection from a non-fitting historical prefix. Dropping a block within the current message would make the request misleading.

## Risks / Trade-offs

- Large image groups → share references, cap values before collection and exercise refusal before append.
- Old journals or missing evidence → accept legacy text-only inputs, check every image binding and refuse unresolved retries.
- Repeating a public entry already carried in selected private history → reuse its selected visual context and preserve distinct attachments within the original message.

## Integration contract

Local callers supply only prepared image groups. The connector computes visual costs and enforces route compatibility and final provider limits. The runtime owns visibility, journal identity and selection. Memory keeps the same typed records for live and historical views. Relay submissions retain their existing text-only authority.

## Operational surface

The selected mode and existing transcript permissions apply. Images remain in conversation records and typed exports with no independent expiry. Native behavior tests use isolated stores and synthetic providers.
