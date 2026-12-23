# Proposal

## Why

A signed-out subscription user currently exits before reaching the composer. Replacing the login also requires a restart, and a resumed session can then send earlier work to a different account without a decision from its owner. People should be able to recover sign-in inside the terminal and decide where their project's context goes.

## What Changes

- Add native `/auth`, `/login` and `/logout` commands, transient guidance and a signed-out composer with local controls.
- Use the existing browser handoff, device flow, checked grant and logout operation. Refresh the active subscription picker from an independent catalog request.
- Pin active inference to a checked login and require affirmative terminal approval before sharing existing project context with an unknown account.
- Distinguish the initial destination on a verified empty store from approvals on later account changes. Refuse an unconfirmed headless destination with actionable structured output.

## Capabilities

### New Capabilities

### Modified Capabilities

- `command-registry` covers the three working commands and their busy policy.
- `interactive-composer` covers signed-out draft retention, transient guidance and queued input.
- `provider-tools` covers subscription admission and checked account replacement.
- `model-catalog` covers the active picker after login.
- `headless-run-stream` covers refusal and repeat use under the first account.

## Impact

The terminal app owns destination review, private approval records and presentation. The connectors retain credential and transport knowledge. Memory exposes its checked store identity and the terminal can await runtime cancellation. No new credential store, dependencies, Dolt schema or service protocol changes. Existing unrecognized projects require a first terminal decision before sending context.

## Surfaces

- [x] interactive — command help, terminal controls, status, draft and queue
- [ ] deploy — no release or runtime topology changes
- [x] integration — native OAuth, revocation and subscription catalog
- [x] agent-behavior — inference admission on the configured subscription route
