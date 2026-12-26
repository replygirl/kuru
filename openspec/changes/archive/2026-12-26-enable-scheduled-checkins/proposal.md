# Enable recurring check-ins

## Why

A person who approves a check-in should be able to close Kuru. The operating system can launch short-lived work, while the user's durable choices and the normal session rules decide what may run.

## What Changes

- Add an interactive enrollment command for one paired conversation, a purpose and a minute interval. Show the full audience and limits at review.
- Register one per-user wake-up through the platform scheduler on first consent and use the recorded profile at launch. Refuse activation if registration fails.
- When work is due, defer to an active receiver or start a one-shot sender using saved credentials. Apply held off messages before considering contact.
- Document enrollment, updating, background limits, records and how to stop. Test with isolated synthetic services.

## Capabilities

### New Capabilities

### Modified Capabilities

- `scheduled-check-ins` — let a person approve a plan from a local terminal and service it while Kuru is closed.

## Impact

Changes command parsing, private scheduler lifecycle, single-send dispatch, app tests and user docs. This uses the existing platform wake-up and gateway APIs. The calendar entry has no message, session, project or credential content.

## Surfaces

- [x] interactive — local purpose, destination, frequency and confirmation
- [x] deploy — per-user scheduler lifecycle and executable selection
- [x] integration — private profile state, installed gateway tokens, receiver lease and session dispatch
- [ ] agent-behavior
