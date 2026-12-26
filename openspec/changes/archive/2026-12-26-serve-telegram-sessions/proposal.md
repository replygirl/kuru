# Proposal

## Why

A person wants a Telegram message to reach one chosen Kuru conversation while no terminal is open. The gateway must stay outside project authority until it has recognized a permitted sender, disclosed how replies and memory work, and checked the destination.

## What Changes

- Add a foreground `kuru gateway run` and inspectable local status. Use the user's bot credential, with an ephemeral pipe option when desktop storage is unavailable. Connect Telegram first.
- Keep pairing, group addressing, notices, command handling and delivery reconciliation ahead of provider work. Select an active session only in the approved workspace, creating a fresh one on the first authorized turn.
- Use the existing control host, permission rules, hooks and image path. Route an unresolved ask only to the locally configured reviewer and accept a named allow-once or denial. Hide personal context from group and guest turns.
- Deliver settled public text to the originating room and topic. Handle unavailable voice support explicitly. Keep bot credentials, raw failures and private records out of replies and local status.
- Prove delivery and recovery with an isolated platform, real project memory, a scripted provider, command-line export and an actual terminal. Keep a busy driver intact. A separate integration will attach to an existing driver with the correct permission scope.

## Capabilities

### New Capabilities

- `messaging-service` — explicit gateway lifecycle, authorized session delivery and restricted remote answers.

### Modified Capabilities

None.

## Impact

Affects the Kuru CLI, controlled launches, the gateway package and local state, protocol and command references and native tests. Unix process test support provides an interrupt for an owned, unreaped fixture child. Reuses the existing channel journal, identity checks and permission service. No external listener, additional runtime executable or service credential is needed for tests.

## Surfaces

- [x] interactive — launcher, status, remote notice and answers
- [x] deploy — private installation state and outbound messaging
- [x] integration — Telegram, normal launch and real session control
- [x] agent-behavior — public messages and tool approval handling under existing safety policies
