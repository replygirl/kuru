# Proposal

## Why

The native history fixture can preserve authenticated values and the owner can provision or recover a directory key. Those guarantees need to apply to every protected column and to every live, historical and backup read before Kuru offers project sealing.

## What Changes

- Give a sealed project a random data key wrapped under the directory key. Record only a bounded public descriptor in its checked identity and native backup manifest.
- Encode protected values at the owner before SQL and open them only in the selected memory scope. Keep logical limits, search visibility, historical comparison and plain reads intact.
- Connect the owner to checked first creation, existing-only recovery and independent backup verification and restore. Keep command activation and plaintext conversion separate until protected storage is verified.

## Capabilities

### New Capabilities

- `sealed-project-memory` covers protected values and key admission in the owner.

### Modified Capabilities

- `versioned-memory` covers the next checked schema and preserved logical bounds.
- `project-memory-backup` covers the protected identity in independent images.

## Impact

The memory package owns storage, migrations, private recovery and backup metadata. The workspace adds one maintained authenticated-encryption library. No command, terminal, provider or default configuration change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
