# Design

## Context

The server serializes accepted turns with the harness guard. Project memory already supplies catalog checks, a checked driver transition, scoped turn IDs, durable interruption and typed publication.

## Goals / Non-Goals

Use those primitives for each A2A conversation. Keep one running turn per listener and preserve authoritative replay. Avoid a separate session mapping service, an extra task store, a new session picker or a private protocol revision.

## Decisions

- Derive a bounded session ID from the conversation under a distinct domain. Require the exact typed retained conversation marker before resuming. Prefix matching alone could accept a coincidentally named user session.
- Match the creation receipt and require the new session to be free of runtime state at selection. The checked driver then acquires that same catalog row. A local operator claiming and releasing the row in between cannot contribute prior work to the new client.
- Skip exact machine-generated listener and client locators for automatic local continuation. The ordinary path still requests one catalog record. For explicit selection check the actual retained binding, including the already-selected fast path and owner recovery. Local users can inspect the transcript and fork a settled public prefix.
- Replace the local-admission flag with a closed origin. Only a reviewed ingress request can record the A2A origin, and the retained prompt, raw target, role and context must all match before reuse. A hand-built session label or matching message ID provides no authorization.
- Store optional origin metadata on the existing journal, with status time and cancellation evidence in the same checkpoints. Existing rows stay readable. Inbound interruptions become terminal within this context even before dispatch. An unresolved turn cannot be silently started again.
- Validate the text-only boundary before selection. The checked driver retains ownership through provider work, terminal publication and cleanup. Reusing an idle context needs no re-selection.

## Risks / Trade-offs

Legacy ingress had no proof of a conversation boundary. New requests create isolated contexts and legacy records remain local. A partial or malformed binding blocks access to that session. A bearer authorizes ingress on this project, so every holder of the bearer is trusted and operators must keep it private.

## Integration contract

Follow the [A2A 1.0 specification](https://a2a-protocol.org/v1.0.0/specification/) for context, identifier and text content, plus the JSON-RPC errors for unsupported media, extended cards and push methods. Retain direct request cancellation and the existing checked public turn for exact part targets.

## Operational surface

A caller must keep the returned context ID for follow-ups or retries. Each omitted context starts a separate session. Keep existing session lifecycle and driver release behavior. No new flags, keys, secrets or deployment steps.
