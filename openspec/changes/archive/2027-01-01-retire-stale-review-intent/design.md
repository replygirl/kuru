# Design

## Context

A user can correct the request before the next actor inference or answer a public question. A classifier sees only the initial submission. The turn inbox and the review loop have independent lifetimes, so the initial permission evidence can become stale, even during a pending assessment.

## Decisions

Let the inbox invalidate only this submission's reviewer with the existing one-way cancellation primitive. Invalidate when the inbox accepts a draft for the running turn or receives a public exchange. Check any early ticket at attachment too. Stop a pending assessment, check the signal again at the final decision, and let the ordinary prompt handle unresolved actions. Workers share that review lifetime. No additional input or answer is sent for classification. An explicitly separate queued turn has its own inbox.

## Operational surface

The installed terminal uses its existing per-conversation input queue and permission prompt on every supported host. The regression runs the real terminal against a loopback HTTP fixture on an ephemeral port and uses a fake key and isolated Dolt data. No service or binary requirement changes.

## Risks / Trade-offs

Withdrawing an accepted ticket cannot restore the old evidence. The current turn can ask more often. The next turn starts with its own eligible review and the original private settings. An already committed operation cannot be recalled. Earlier model requests may still incur usage.
