# Design

## Context

The independently archived Messages adapter and the routing work share a provider factory, an optional usage record and the HTTP dispatch path. Configuration must select one consistent recipient through all three.

## Decisions

Use the existing per-route pool and its operation-scoped tool pin. Keep each credential's Messages transport and signed continuation private. Use the shared HTTP rejection policy and emit one outcome per accepted stream before handing off a complete answer. The merged ledger validates both optional cache writes and per-attempt outcomes.

## Risks / Trade-offs

Taking the built-in key before checking a pool could authorize the wrong payer. Treat a configured pool as the sole source and keep named connections independent. A rejected live tool continuation cannot move, even after a rate limit. An accepted stream that fails or is interrupted cannot trigger a replay.

## Operational surface

The same native application and private memory service handle the existing flags and commands. No new port, environment variable or storage service. Fixtures use temporary roots, synthetic variable values and loopback-only peers.

## Integration contract

The Messages adapter uses the selected endpoint's model and Messages paths, explicit version header, and its own API key header. Attempt status, cancellation, cumulative input and optional cache components follow the existing normalized contract. Verify the .42 ledger and historical rows against managed storage. No live inference or credential access.
