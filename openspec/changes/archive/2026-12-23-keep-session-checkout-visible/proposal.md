# Proposal

## Why

A session label now sits between the live state and the checkout in the session picker. A long title can push the checkout outside the panel right when a user is deciding which directory will receive a shell command. The linked-worktree PTY lost the expected state and checkout pair on d07e80e3c.

## What Changes

Keep a live, moved or unavailable checkout next to its status. Retain title priority for available saved sessions and keep both fields searchable. Preserve exact session IDs, existing status text, and handling of control characters in checkout names.

## Capabilities

### Modified Capabilities

## Impact

The TUI session picker and its rendering regression test. No change to the session record, selection authority, JSON output, or shell routing.

## Surfaces

- [x] interactive — session picker
