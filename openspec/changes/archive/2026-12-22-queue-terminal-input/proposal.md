# Proposal

## Why

A busy terminal accepts typing but ignores Enter. People need to keep composing and choose the order of follow-up messages without losing work or sending an entry to another conversation.

## What Changes

- Show a session-local queue with selection, discard and take-back controls, keeping literal drafts and paste data intact.
- Submit one entry after each successful settlement using ordinary dispatch and fresh review channels. On cancellation, failure, a session change or a picker, return messages to the composer and show withdrawn commands separately.
- Make busy behavior part of the command registry. Keep reviews in control of their keys and report unsent entries on quit.
- Exercise the real terminal on Unix and Windows and update the guide and references.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-composer` gains ordered unsent entries and lossless recovery.
- `command-registry` defines which commands can run, wait or must be refused during work.

## Impact

Terminal view, rendering, submission, registry, terminal tests and documentation. No runtime API, persistence format, new dependency or change to permission scope.

## Surfaces

- [x] interactive — terminal composition and commands
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
