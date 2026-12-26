# Proposal

## Why

An existing project may contain years of revisions and private branches. Its owner needs to survive a crash or a refused keychain request while changing the storage representation. A checked conversion needs to keep one authoritative project through publication and account for the previous copy until it is removed.

## What Changes

- Expose one explicit memory maintenance operation on an existing project. Keep personal stores, automatic opens and ordinary attached sessions outside its authority.
- Record the exact source and fresh stage under the project's startup, service and maintenance barriers. Reconstruct history privately and authenticate the replacement before retiring any plaintext.
- Recover an interrupted move to the original store until publication. After publication keep the replacement and track any old copy until an explicit retry verifies and finishes removal.
- Prevent purge, fresh creation and restore from overtaking pending conversion. Preserve existing legacy import choices, separate backups and the original SQLite input.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `sealed-project-memory` covers explicit existing-project admission and completion.
- `memory-store-lifecycle` covers guarded moves, recovery and checked cleanup.

## Impact

The memory facade owns admission and interruption handling. The existing project control record gains a typed, mutually exclusive sealing entry. The CLI, first-use terminal presentation and user setting remain separate work. No schema or service wire change is required.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
