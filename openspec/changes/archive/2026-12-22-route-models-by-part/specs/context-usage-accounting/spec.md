# Spec Delta

## ADDED Requirements

### Requirement: Per-actor model facts and provider timing

Before dispatch the runtime SHALL resolve one model and effort for the acting identity. Context window, output bounds, compaction fit, request, cache identity and frozen price MUST use that resolution for the applicable phase. The durable invocation SHALL retain effort and provider attempt durations when known. Timing excludes permit waits and context preparation. Compaction stays a separate invocation. Missing historical time remains unknown.

#### Scenario: Two actors in a turn
- **WHEN** two participants use models with different windows, reserves and prices
- **THEN** their requests, fit decisions and usage records use their own model facts, including consultation, dream and compaction work.

#### Scenario: Wait, compaction and retry
- **WHEN** a request waits for a permit, compacts and then retries provider inference
- **THEN** provider time excludes the wait. The compact invocation has its own time and the ordinary attempts are distinguishable.

### Requirement: Actor totals share the session ledger

An on-demand actor breakdown SHALL fold the same immutable invocation evidence as session usage, retaining every stable actor including archived parts and relationships. Summed counts and token components MUST match the session fold. Failed, cancelled and incomplete work keeps the same evidence, uncertainty and unapplied-price labels. Provider time is a sum of attempts, independent of wall time.

#### Scenario: Incomplete and historical records
- **WHEN** a session contains partial, pre-timing, dream, consultation and compaction records and an archived identity
- **THEN** each invocation contributes once to the corresponding actor, with unknown time and price reported honestly.
