# Design

## Context

Shell and hook workers outlive the futures which launched them. Their observers can lose a caller or an entire runtime. Unix additionally has phase-sensitive signal authority, a process-wide admission cap and delayed retries. The native cleanup code already observes checked ownership and shrinking membership.

## Goals / Non-Goals

**Goals** include reusing those observations with bounded state and independently preserving caller policy.
**Non-goals** include changing launch environments, command parsing, trust, output retention, hook selection, the MCP transport or user-configured time limits.

## Decisions

1. Represent omitted hook durations directly. Inferring the default policy from a numeric value would change an explicit 5,000 ms command or 120,000 ms aggregate. The existing validated values continue to select total limits.
2. Observe actual worker progress within existing read and write paths. Count each stream independently up to its retention limit, and count irreversible phase changes. UI events may be dropped and unrestricted output could indefinitely refresh an idle waiter.
3. Follow checked native observations until confirmed settlement or a stalled phase. Retain Unix shell's existing registration and paced retries, where replacing that owner with a generic wait would lose cancellation and admission invariants. Hook and Windows cleanup can share the native termination helper.
4. Keep caller-loss checks and cleanup authority independent. Observers report stalls without taking process control. A retained owner releases the invocation hold only on confirmed settlement.

## Risks / Trade-offs

- Long silent commands can still stall → preserve the existing explicit total overrides.
- Lost or unrelated observations can renew a wait → use per-owner evidence, no renewal on polls, redraws or unbounded overflow.
- An escaped writer can keep a pipe open → bound the drain by inactivity and fail closed on an incomplete hook.
- Configuration authority could collapse explicit and omitted policies → verify a distinct reviewed digest and published schema defaults.

## Operational surface

The existing native Kuru binary and command owners run under the current workspace approvals. Shell tool help and hook examples describe the timing policy. No new bind address, secret, executable, network connection, runner, supported architecture or managed service is introduced. Unix retains its process-wide admission cap.

## Integration contract

Existing command JSON, argv, environment, hook event IDs, output shapes and schema version stay intact. Omitted optional timing fields select default inactivity and explicit positive integers select the existing millisecond totals. Real local commands and the checked-in schema exercise the native consumer contract. Fixtures use isolated stores, fake secrets and no external account.
