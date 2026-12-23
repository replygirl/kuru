# Proposal

## Why

People who work in a subdirectory want earlier notes and summaries from
parent projects to follow the right parts. A child must respect each
parent's privacy, storage and provider choices.

## What Changes

- Read bounded parent records through the admitted actor's visibility
  policy. Select one committed revision per parent for a turn, label
  records by directory and trim distant sources first.
- Require the parent's own destination confirmation before sending its
  records to a provider. Keep private choices in the app, let the person
  approve a named selection through `/parents` and report refusals during
  noninteractive runs.
- Keep the session's own workspace and writable project unchanged. Show
  which stores are in use, and explain local-only maintenance.

## Capabilities

### New Capabilities

### Modified Capabilities

- `parent-memory` adds actor reads, request budgeting, confirmation and
  disclosure to checked parent discovery.

## Impact

`kuru-memory` stages authorized records, `kuru-connectors` identifies the
actual destination and `kuru-runtime` checks grants and assembles bounded
provider inputs. `kuru` owns presentation and private approvals. Update
the commands and memory guides, embedded database tests, fake provider
captures and native terminal fixtures. Existing schema and wire operations
suffice.

## Surfaces

- [x] interactive — selection and approval in the terminal
- [ ] deploy
- [x] integration — read-only stores, provider route and private grants
- [x] agent-behavior — origin-labelled optional actor context
