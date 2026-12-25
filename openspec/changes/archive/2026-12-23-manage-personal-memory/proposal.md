# Proposal

## Why

A person needs to inspect and remove personal records even in an untrusted directory, after signing out, or when the current project leaves personal memory off. They also need to know what survives a project purge and which backup to keep.

## What Changes

- Select the existing personal identity explicitly with `kuru memory --personal`. Support status, history, bounded notes, individual forget, active export, complete backup, verification, same-identity restore and confirmed purge.
- Keep the private identity after purge. Refuse project remapping and foreign identities for personal images. Retain full project backup and restore behavior.
- Identify the selected scope and exclusions at the command line. Preserve machine-readable output and the account-free project controls.
- Cover native service admission, owner and purge races, exact restored identity, independent project rows and provider-free subprocesses. Document recovery, backups and the separate effects of each control.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `personal-memory` gains scope-specific inspection, removal, export and recovery.

## Impact

- Changes `packages/kuru-memory` maintenance, backup identity validation and the personal owner operation allowlist. Uses existing private requests and SQL records.
- Changes command selection and output in `apps/kuru-tui`, real storage and command fixtures, contributor documentation and public memory documentation.
- No provider route, project configuration, session choice, actor access, prompt or dream change.

## Surfaces

- [x] interactive — terminal commands, scope labels, confirmations and direct recovery
- [ ] deploy
- [x] integration — private owner, native storage, checked publication and restore
- [ ] agent-behavior
