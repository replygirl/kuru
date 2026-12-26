# Proposal

## Why

People currently copy prompts and UI definitions into separate directories and have to remember what came from the same author. A reviewed package should install as a unit, report its source and be easy to remove without affecting private session state.

## What Changes

- Introduce a bounded, self-contained package manifest and `kuru package` commands to review, install, inspect, list, update, disable and remove local packages.
- Activate declared skills, commands, themes and mode files through the existing configuration snapshot and native catalogs, with user authority and existing limits.
- Ship a small example and a public reference for authors, the review boundary and compatibility.

## Capabilities

### New Capabilities

- `extension-packages` — review and activate user-installed contributions as a coherent package.

## Impact

Changes the core configuration and prompt readers, user-owned state, application commands and help, test fixtures and docs. A later change adds process definitions and repository requirements. Archives and explicit remote fetch are independent increments. The local path needs no new tools or services.

## Surfaces

- [x] interactive — terminal review and decisions
- [ ] deploy
- [x] integration — local package lifecycle and configuration
- [x] agent-behavior — prompt and mode contributions
