# Proposal

## Why

Long drafts can be easier to prepare with a familiar editor. Leaving the session to edit or pasting back from another terminal risks losing text or submitting it prematurely.

## What Changes

- Give Ctrl+O to the idle interactive composer. Pass the whole draft, including collapsed paste text, to the person's editor and accept a checked save as one reversible draft edit.
- Select VISUAL then EDITOR with arguments from the invoking environment. Name the platform fallback when neither is configured.
- Hand over the terminal and return to a fully drawn session on success, editor failure or interruption. Keep private staging outside file tools and preserve the original draft on any unconfirmed handoff.
- Cover native terminal behavior and update usage, interface and visible help.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-composer` covers idle editor selection, private staging and reversible import.
- `native-platform` covers foreground attachment, native interrupt handling and restoration.

## Impact

The terminal app hands the retained private data directory to the interactive session. The platform owns native process and terminal mechanics. Use the workspace's existing signal utilities and pin the existing Unix argument parser for direct use. No new settings, prompt routing, shell authority, provider, memory schema or service behavior.

## Surfaces

- [x] interactive — composer key, feedback, restored screen and help
- [ ] deploy
- [x] integration — user-selected editor and native terminal interfaces
- [ ] agent-behavior
