# Proposal

## Why

A recorded vote for agreement alone cannot distinguish colleagues who have different conditions in mind. Some approved mappings require a concrete trade-off or a checked alternative. The runtime should be able to keep a disagreement open until the profile's evidence is present.

## What Changes

- Let a declared conflict ask for one stated condition, an aim with a limit and remaining uncertainty, or an alternative with a practical test.
- Let each member offer or revise its own bounded terms. Close only when all active members agree on the same terms.
- For the tested option, require an actual current successful check by the closing actor in a prior invocation. Preserve existing budgets and permissions and leave unsupported claims unresolved.
- Keep the original reference choices and stored records readable. Apply the generic option to particular profiles separately.

## Capabilities

### New Capabilities

### Modified Capabilities

- `mode-policy-contract` resolves and validates typed agreement choices, member terms and checked alternatives.
- `mode-policy-dispatch` binds settlement to current authorized actions and a checked conflict row.

## Impact

Core interaction rules and declaration validation, runtime conflict and work receipt handling, ordinary action projection, isolated behavioral checks and the author guide. The existing checked conflict row gains optional fields. No SQL change, additional service operation, command, dependency or default grant.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior — conflict context, attempted settlement and tool receipts
