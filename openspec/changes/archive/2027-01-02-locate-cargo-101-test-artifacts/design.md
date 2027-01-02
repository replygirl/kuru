# Design

## Context

The prefetch command writes a verified supervisor under the profile directory. Cargo 1.101 ran the runtime test at `debug/build/kuru-runtime/<hash>/out/<executable>`. Treating its immediate parent as the profile lost that receipt. The new package directory also lacks the hash suffix expected by the coverage cache importer.

## Decisions

Derive the profile once from the bounded Cargo path components and share it with the direct supervisor path used during coverage. Do not probe ancestors for executables or retry with a different authority. Keep snapshot selection explicit. Both observed layouts need to work while a previous cache can still be restored.

Treat current dependency outputs as package directories containing hash-named units. Check the package name against the workspace set, check the unit structure and apply the existing recursive private-state, raw-profile and link checks before transfer. Use the same logic on import and export. Keep the seed optional.

## Risks / Trade-offs

Cargo may change its internal directories again. Regression fixtures cover the known forms, partial matches and malformed trees. An unrecognized cache layout must be refused. A missing supervisor must still fail the test.

## Operational surface

Local tests and the current native CI matrix use the same Rust toolchain. Instrumented suites keep their own supervisor. There are no new credentials, services, cache keys or publishing steps.

## Integration contract

Accept a profile-local binary, the previous `deps` directory and the current `build/<package>/<16 hex>/out` path. Only dependency units are cacheable. Profile-local supervisor snapshots, template state and workspace binaries stay outside the transfer.
