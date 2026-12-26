# Proposal

## Why

The source build now embeds a speech model, but the offline recipes import only the database archive. The exact partition prerequisite test also omits the model preparation step and fails on a correct task definition.

## What Changes

Include the pinned speech model import in the offline examples for Linux and both Windows targets, and retain an exact check of partition prerequisites.

## Capabilities

### Modified Capabilities

## Impact

Contributor and public installation guides and the delivery task test. Existing cache validation, pinning and runtime behavior stay the same.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
