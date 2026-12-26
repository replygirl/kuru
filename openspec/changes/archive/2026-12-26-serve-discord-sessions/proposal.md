# Proposal

## Why

The local receiver can already verify a Discord message, but it cannot deliver one to a person's project. A person using Discord and Telegram should be able to run both with one command and continue on one while the other is down.

## What Changes

- Start a separate connection for each configured channel under the selected local user. A piped token selects only its named adapter.
- Share message admission, one-use review, disclosure, turn reconciliation and public replies between connected adapters.
- Show an independent status and recovery guidance for each adapter. Handle cancellation while a socket or a permission decision is pending.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `messaging-service` — select and operate multiple adapters with one access book and independent connection states.

## Impact

Changes the gateway package, local receiver, status files, CLI help, user guides and isolated native tests. Uses the existing Discord transport and session journal. No new dependency, stored access migration or public listener.

## Surfaces

- [x] interactive — connection status, directional group messages, pairing and one-use approval
- [x] deploy — foreground receiver and private status records
- [x] integration — authenticated Discord HTTP and Gateway, Telegram and the ordinary driver
- [x] agent-behavior — common sender authority and public replies
