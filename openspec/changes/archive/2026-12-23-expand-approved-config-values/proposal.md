# Proposal

## Why

Paths and service settings depend on which machine launches Kuru. Users currently have to duplicate their files or edit a checked project file, and ordinary shell interpolation cannot safely substitute for Kuru's own configuration review.

## What Changes

- Expand `${VAR}` and unset-only `${VAR:-default}` in selected final values, with a literal escape.
- Reserve credential variable names across all sources. Keep permission choices, managed rules and credential references literal.
- Require exact-root review for repository model and effort references. Refuse repository references in execution, filesystem and network authority.
- Keep written values for inspection and surface alias failures separately. BREAKING Existing literal shell interpolations in configuration must escape the opening with `$${`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `configuration-schema` documents and validates supported values, error scope and escapes.
- `workspace-trust` binds repository references to new review claims and limits lookup to approved uses.

## Impact

Changes the snapshot and activation paths in kuru-core and their CLI, memory, provider, MCP, agent and hook consumers. Update the published configuration schema, contributor and user guidance, and exercise native launch fixtures. No database migration.

## Surfaces

- [x] interactive — command diagnostics and workspace review
- [ ] deploy
- [x] integration — configuration consumers and schema
- [x] agent-behavior — effective model and effort choices
