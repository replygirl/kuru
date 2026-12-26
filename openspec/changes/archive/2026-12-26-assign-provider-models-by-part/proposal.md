# Proposal

## Why

A part can select a model, but every actor currently sends its requests to one provider. A person who assigns a different service to one actor needs a way to review that recipient first and see which service handled the work.

## What Changes

- Allow one configured provider, model and optional effort per mode and actor selector in `part_models`. Apply the existing precedence for stable IDs, active names, saved Codex pairs and explicit settings.
- Review repository routing authority at the exact checkout. Ask locally before a second destination receives any project context. Refusals keep the destination idle.
- Resolve the provider alongside the acting part's model for each phase, including private calls, nested compaction, workers and tool continuations. Keep per-provider capabilities, histories, context budgets and price evidence distinct.
- Show the effective source and provider with model selections and usage. Keep remembered model edits specific to Codex.

## Capabilities

### New Capabilities

### Modified Capabilities

- `configuration-schema` defines provider assignments and their precedence.
- `workspace-trust` binds project contributions to the effective routes.
- `provider-tools` selects the checked service and preserves its continuations.
- `chat-harness` exposes the assignment and the local decision.
- `headless-run-stream` reports missing project authorization without a grant.

## Impact

Core configuration and its published schema, runtime selection, actor dispatch, terminal admission, headless errors, related guides and isolated fixtures. The existing private approval record and invocation ledger retain their formats. No migration or new dependency. Fallback chains are a separate change.

## Surfaces

- [x] interactive — terminal provider decisions, model and cost displays
- [ ] deploy
- [x] integration — existing inference endpoints selected per actor
- [x] agent-behavior — a person's choices determine the receiving provider
