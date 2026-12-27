# Design

## Context

The elected starter already owns the service process and the only writer of its private lifetime pipe. The child may be reused by other sessions. Authentication and key selection run inside the project memory package. The existing startup activity record retires before process exit and the starter stops waiting on either event.

## Goals / Non-Goals

Allow an existing protected project to start without an available native credential, keep existing service clients working, and preserve first-use policy. Keep ordinary requests and attachments unchanged. This change does not add configuration sources, enroll a supplied recovery key or expose a command to the terminal.

## Decisions

- A command argument or environment variable could expose the key to process inspection. Select a startup mode with a non-secret launcher flag. Only a recovery launch writes a fixed-size value to the private starter pipe. The owner accepts it before opening storage, then continues observing departure on the same pipe. Closing or cancellation before delivery prevents opening. The ordinary launch and service handshake remain byte-for-byte unchanged.
- Accept a checked, redacted, short-lived recovery input in the memory package. A successful attachment alone could silently accept a wrong recovery key because the existing owner is already unlocked. Authenticate against the exact selected descriptor on an existing connection. Retain no recovery string in the remote session. An owner that has lost its authenticated connection cannot silently initialize a fresh store.
- Keep the owner's original activity contract. Neither an exit status nor an activity field alone covers both failure observations. The owner writes at most one small private key refusal record at a fixed name before retiring activity. Match the derived starter tag and decode a closed set of reasons only after this launch has failed, while the election lock is still held. Failed publication leaves ordinary failure handling intact. Never use this record to authorize an open.
- An existence check by the starter alone would race deletion and first creation. Check new-project policy in the owner. Only an interactive caller may prepare a first key under the existing verified directory lock. Restore and offline inspection keep using their checked local paths.

## Risks / Trade-offs

[Truncated pipe] → Bound the one input on the existing startup window and retain departure semantics after a complete read.
[Stale status] → A record for a different starter, a malformed file or an unreadable directory cannot supply a refusal or change a readiness result.
[Key exposure] → Pass no raw key through arguments, environment, diagnostics, events, RPC requests or stored options on the attachment.

## Integration contract

The terminal supplies only explicit recovery input or a user-selected creation policy with an optional first-use presentation callback. Test callers use isolated directories and synthetic recovery values. Native operating-system credential checks remain a separate gated acceptance task.
