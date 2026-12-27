# Design

## Context

CLI commands can act on a private data directory without starting an inference provider. Selecting an existing session also requires the project's ordinary memory authority and checked session catalog. The sender book and native credential service are provided independently.

## Goals / Non-Goals

Make the account, audience, owner and approval choices legible and reversible from Kuru. Store access independently of credentials. Defer receiving events, launching tools, and connection management to the transport integration.

## Decisions

- Select native entries by checked local directory identity and channel. A global token name would let independent Kuru data roots replace one another's records. Accept a bounded token input from a local pipe, never a command argument, repository file or shell history example. Keep replacement and removal generation checked.
- Reuse the existing checked directory, exclusive operation lock, bounded regular file reads and reconciled replacement. A write to an ordinary path under a working directory could be followed through an alias or raced by a running gateway. Avoid opening the project for access inspection or revocation so those remain available during a trust failure.
- Pair and group operations change only the local book. Pairing captures the project root, native identity and canonical project scope. Full trust remains necessary when serving a message. A redirect additionally requires the destination session in that checkout. Show sender, audience, project and destination in a terminal-controlled prompt, then reacquire the operation lock and compare the exact binding before publication. Holding the operation lock while a person decides would obstruct revocation.
- Use one task tree and generated CLI help. Keep credentials and invitation codes out of logs, prompt text and private session records.

## Risks / Trade-offs

- Native store unavailable or interactive → return fixed local guidance and never fall back to a token file.
- Untrusted checkout or replaced project → withhold the destination. Retain the original binding and keep local revocation available.
- Concurrent account change → refuse stale confirmations and reload the book on the next operation.
- Unbounded input or terminal controls → limit token input before decoding, validate identifiers and render human-facing values safely.

## Operational surface

Use the installed Kuru executable and existing supported targets. Commands bind no address and start no platform connection. Local setup reads one bot token plus Slack's app-level token where applicable through bounded nonterminal input. Only native storage persists them. Account inspection reads no tokens. Cooperative private writers use a short operation lock and fail with an actionable message when another writer holds it.

## Integration contract

Keep raw token bytes inside the bounded, zeroizing setup path and the native store. Use fixed channel names, local directory identity and an opaque per-record generation. The private book and delivery window own their existing independent decoders and caps. Resolve the exact project from the retained checkout, not a display label. A checked local session record must belong to that workspace and remain resumable. Fixtures seed a synthetic installation and invitation in an isolated data root and exercise the real command line and private file operations.
