# Proposal

## Why

An answer can express more than the speaker's point of view. The person using Kuru needs to distinguish the public voice, what contributed to the response and what was held back, without exposing private drafts or introducing a supervising actor.

## What Changes

- Add optional expression statements for silent influences, ways of speaking, public faces and a passive position. Derive the effect of a wordless contribution from the existing checked degree and target.
- Retain a bounded account of each public reply, its public speakers, relevant contributions, frame, condition and visible differences between modeled activation and expression. Make the record readable across restart and replay.
- Expose presentation labels in the terminal and headless output. Offer deliberate face changes and an optional, isolated observation of a settled reply.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mode-policy-contract` admits and checks expression and observation statements.
- `mode-policy-dispatch` preserves contribution identity, enforces passive observation and records public attribution.
- `command-registry` supplies reply inspection, face selection and optional observation.
- `headless-run-stream` describes public speaking labels on configured replies.

## Impact

Core policy definitions and validation, runtime requests and session records, terminal commands, headless output and documentation. Existing profiles and stored replies without these settings retain their original presentation. No new dependencies or schema migrations.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior

## Agent behavior

Wordless units can influence scoring without being treated as authors of speech. An explicitly declared public exchange may add one bounded response by the second participant. Observation has no route to send messages, exercise tools or affect later decisions.
