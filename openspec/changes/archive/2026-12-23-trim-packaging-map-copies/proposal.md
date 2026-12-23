# Proposal

## Why

The Linux offline acceptance run on 18fdea43 rejected its own coverage executable before installation. After stripping symbols the private copy was 134,788,712 bytes against the 134,217,728 byte shipping budget. The copy carries duplicate source mappings that the coverage report reads from the original binary.

## What Changes

- Omit the two LLVM source mapping sections from the Linux fixture copy during the existing symbol strip. Keep the executable instrumentation, counters, runtime names and original reporting artifact.
- Exercise this distinction with an instrumented native fixture, including in ordinary Linux test runs. Require its profile and preserve source identity and the real package bounds.

## Capabilities

### Modified Capabilities

None.

## Impact

Affects the TUI embedded runtime acceptance fixture and developer documentation. No production binaries, archive policy, dependencies, selection rules, coverage calculation or thresholds change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
