# Proposal

## Why

A package author can already share prompts, modes and colors. People also need to review which programs a package can start, and a checkout needs a safe way to tell them that a package is missing.

## What Changes

- List bounded hook commands, arguments, MCP commands and endpoints in the existing exact-content review. Warn that an approved process runs with the person's account authority.
- Contribute only through ordinary hooks and MCP definitions. Keep explicit definitions intact and keep package text away from credentials.
- Admit optional package name and digest expectations to the workspace trust manifest. No installation or download follows from a declaration.
- Reuse the existing structured refusal for direct file tools so unattended callers can distinguish a missing reviewer from explicit denial.
- Extend the package author guide, configuration schema and executable fixtures.

## Capabilities

### Modified Capabilities

- `extension-packages` — executable declaration review and activation.
- `workspace-trust` — inert package expectations.
- `configuration-schema` — strict package declarations.
- `provider-tools` — structured headless file permission outcomes.

## Impact

Kuru core, the fixed package CLI, trust review, package and project references, native and terminal checks. No storage migration or new execution engine.

## Surfaces

- [x] interactive — package preview and workspace review
- [ ] deploy
- [x] integration — existing process and MCP protocols
- [x] agent-behavior — tool and hook authority
