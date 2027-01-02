# Proposal

## Why

Cargo 1.101 puts test executables in a package and hash directory under the build profile. The old lookup treats the nested output as the profile itself, so live tests fail to find the prepared Dolt supervisor. The coverage seed also rejects dependency units from this layout.

## What Changes

- Locate the profile from the exact Cargo test path shape, sharing the result for snapshot, template and instrumented supervisor lookup. Keep direct profile executables and the previous deps layout working.
- Preserve dependency cache reuse on Cargo's new layout while excluding workspace units, private state, profiles and links.
- Exercise both layouts and confirm the current pinned compiler's paths in live tests.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. The existing supervisor selection and evidence-neutral cache requirements still apply.

## Impact

Changes are confined to kuru-memory test support, the kuru-delivery coverage helper, tests and contributor documentation. The packaged runtime and cache trust policy are unchanged.

## Surfaces

- [ ] interactive — commands and UI
- [x] deploy — native test and coverage jobs
- [x] integration — Cargo output layout
- [ ] agent-behavior — model, prompt and tool policy
