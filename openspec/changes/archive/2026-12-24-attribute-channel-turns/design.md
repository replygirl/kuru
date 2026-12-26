# Design

## Context

The control host already owns a single driver and the runtime owns input admission. Public session records store the prompt separately from a typed, versioned result body. The session picker, transcript and exporter read this same public chain. A regular attached client may queue and steer work but has no platform identity.

## Goals / Non-Goals

Keep one admission and settlement path. Adapters, credentials, group authorization, guest service setup and listener lifetimes remain outside this in-process step.

## Decisions

1. Issue a stable operation identifier from checked delivery coordinates. Give the local caller one narrowly typed channel handoff. Extending the ordinary submit RPC to accept caller-chosen turn identifiers would let unrelated clients guess identifiers and mix surfaces.
2. Bind the source to the journal and persist it on the public node in the same admission transaction. A side index could diverge on a lost reply, fork or restore. A separate body version allows older readers to refuse an unknown shape. Leave prior encodings untouched when the source is absent.
3. Keep answer rights on the existing control host. Only its restricted role may receive a specific tool question. Forwarding the host's full launch client would expose authority to configure grants and read unrelated observations.
4. Render the source as a label. Concatenating the channel name into user text would change prompts, copied text and attribution under a rewrite.

## Operational surface

The host runs in the existing Kuru process with the same leased session and native supervisor. This change adds no listening socket, secret requirement or platform connection. Reopened sessions label the origin beside stored text. Native checks run in a disposable project with fixture responses and do not use an external channel.

## Integration contract

Only the trusted in-process caller can construct the delivery handoff. The control host retains the checked turn identity and delivers one bounded review under the existing review authority. The memory owner validates source grammar independently, keeps the old absent case and pins the expanded private contract at 2.35. Public export includes only the source identifiers, separate from the text.

## Risks / Trade-offs

- [Large or misleading labels] → Validate bounded machine identifiers before admission and on every persisted read. Include no credential, untrusted display name or free-form addendum.
- [Replayed effects] → Use the existing journal and checkpoint tests for restarts, changed requests and incomplete work. Do not infer success from transport completion.
- [Stale reader] → Update the private protocol fixture and exercise downgrade refusal against the old body shape.
