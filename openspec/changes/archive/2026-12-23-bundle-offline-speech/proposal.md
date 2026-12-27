# Proposal

## Why

Dictation must work on a fresh machine without asking the person to download a model or connect a paid account. A developer needs to be able to confirm what the installed application actually contains.

## What Changes

- Prepare the small pinned English speech model with the existing delivery helper and verify the bytes again during the application build.
- Ship the model, local recognition and synthesis engines and notices in the executable. Provide offline checks and notice access without microphone or speaker use.
- Exercise the same check on a packaged fresh install and after update. Keep the size limits used by older clients.
- Document the package-owned preparation task, mirror import and CI handoff.

## Capabilities

### Modified Capabilities

- `local-speech` — deliver the offline recognizer and processor notices with the installed application.
- `embedded-runtime` — exercise speech in ordinary builds and cold offline installation.

## Impact

kuru-connectors, kuru-delivery, kuru, package mise tasks, native and coverage workflows, application packaging tests and documentation. No new runtime downloads, listener, secret or device activation.

## Surfaces

- [x] interactive — installed diagnostic commands
- [x] deploy — hermetic native builds and test artifacts
- [x] integration — immutable speech model input and licences
- [ ] agent-behavior
