# Design

## Context

An archive inventory supplies the Unix permissions that later serialization assumes. Delivery code makes similar assumptions after checking helper state, stage ownership and instrumented test partitions. Some use direct assertions at a distance from those checks.

## Goals / Non-Goals

Carry the checked values through output and cleanup. Remove redundant assertions and keep the release format, validated inventory, compatibility and process observation rules stable. Do not change retry budgets or start a new installer protocol.

## Decisions

1. Bind the validated payload in each branch where possible. A second lookup with a fallback could let corrupted evidence look complete.
2. For genuinely optional data, reuse the existing error type before an effect or within the existing cleanup path. A caller-wide panic catcher cannot prove the state of a staged installation.
3. Use a local reason only for a fixed invariant forced by an infallible interface. Broad exemptions could hide future unchecked data.

## Risks / Trade-offs

- [Risk] Losing owned handles while a helper runs → Keep the observer, drain and termination checks together, and test timeout and failed-handoff paths.
- [Risk] Changing archive or report bytes → Compare against existing deterministic inventory and line fixtures.
- [Risk] New error paths changing update recovery → Exercise retained stage and replacement identity checks.

## Seam ownership

Archive parsing owns compressed and expanded ranges. Delivery owns the verified inventory, stage lifetime, observation of spawned helpers and the release or coverage reports. The platform still owns checked handles and process primitives.

## Integration contract

Check the same release members, paths, modes and byte limits as before. Preserve legacy managed updates, Unix process collection and Windows helper termination. Reject malformed external reports through their parser error paths.

## Delivery fixture boundary

The advisory scanner fixture is compiled with the tooling feature. Its isolated Git helper and bounded job deadline also serve test callers. Keep their checks available to the binary through fallible helpers and leave the assertion wrappers in test-only code. The binary still builds under the tooling feature. Existing tests retain their helper signatures, isolated Git environment and failure diagnostics.
