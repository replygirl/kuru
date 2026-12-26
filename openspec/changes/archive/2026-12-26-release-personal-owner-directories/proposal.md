# Proposal

## Why

On Windows a personal owner uses its store as its working directory until the process exits. A hosted experiment observed 19 of 30 immediate data-root renames fail after the owner lock released, while none of the project owners blocked a rename.

## What Changes

Start independent Windows personal owners in the native system directory. Retain the separately verified personal path, the exact scope and service arguments, and the current working directory rules for projects and Unix.

## Capabilities

### Modified Capabilities

## Impact

The service launcher and a Windows regression in kuru-memory change. No new authority, data format, RPC or retry is involved.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
