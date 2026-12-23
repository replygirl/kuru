# Proposal

## Why

A person checking a build or working tree in Kuru has to switch terminals to run their own command. Copying raw shell output into a prompt can expose credentials and starts a model turn before the person is ready.

## What Changes

- Recognize a leading ! only on explicit submission of a person's idle draft. Keep busy drafts intact and never interpret command expansion or model output as a shell request.
- Run under existing shell policy with the usual review choices, finite environment, closed input, bounded capture and owned cancellation. Keep this direct operation outside actor hooks.
- Present and persist labelled redacted command, exit and output as a distinct user entry. Preserve its identity on resume and fork, apply ordinary public visibility on later prompts and never count it as a model turn.
- Update visible help, public docs, real terminal fixtures and the authenticated memory contract.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-composer` covers deliberate shell submission and handling during work.
- `provider-tools` covers the direct shell operation through existing policy and native cleanup.
- `session-lifecycle` covers distinct, durable labelled user evidence in the conversation.

## Impact

The terminal app, runtime, connectors and memory service share the operation. The local memory protocol gains typed checkpoint and public record variants with a new compatible-client floor. The existing public chain and text columns can represent them without a schema migration. Older applications cannot read the new record type. There is no new shell, configuration authority, dependency or deployment.

## Surfaces

- [x] interactive — submission, review, cancellation, feedback and help
- [ ] deploy
- [x] integration — checked local service wire format and native process
- [x] agent-behavior — redacted user evidence in subsequent public context
