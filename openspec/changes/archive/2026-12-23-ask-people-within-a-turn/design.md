# Design

## Context

The tool host already admits serial native calls, the terminal has an operation-bound question channel, and the memory service can append checked public additions at a known request boundary. The current addition is always a prompt and is copied to composer history. A part asking something in public needs distinct authorship and no new prompt entry.

## Goals / Non-Goals

Share those three boundaries. Keep the ordinary path unchanged when no question is asked. Only a local terminal may answer. The question neither creates authority nor allows a remote control client to impersonate the person.

## Decisions

- Give the question its own native identity. Emulating it with a permission request would make a reply ambiguous and expose grant controls.
- Use the existing bounded request and one-shot response with a visible public form. Inferring a reply from subsequent text could consume an unrelated draft. A dismissed question has its own explicit result.
- Distinguish the part and the person in a typed public addition on the original pending node. Encoding attribution solely in ordinary prompt text could allow a typed prompt to forge an exchange. A side database would separate the exchange from its checked turn and replay order.
- Persist the checked response through the existing checkpoint and reconcile against the captured node. An event alone cannot prove the answer after restart.

## Risks / Trade-offs

- [Sensitive responses] → Show the public destination, bound and check both directions, and keep third-party questions separate.
- [Answer races interruption] → Wait cancellably for a person, then settle the checked write before acting on the answer.
- [History compatibility] → Retain the old default shape and reject inconsistent attribution. Pin the changed private contract.

## Integration contract

`ask_user` carries one bounded question. A checked answer, dismissal or structured unavailability returns through the normal tool receipt. The service accepts one attributed exchange only at the expected active turn and generation. No network or database call remains open while a person types.

## Operational surface

Exercise real terminal frames and managed memory in isolated fixture processes. Confirm cancellation, reopened history, exact replay and headless operation. The ordinary terminal and service continue using the existing session and permission authorities.
