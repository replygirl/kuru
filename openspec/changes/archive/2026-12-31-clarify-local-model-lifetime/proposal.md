# Proposal

## Why

The word “releases” can suggest a user has to download the optional model again after every break.

## What Changes

- Explain what stays on disk and what leaves RAM in `docs/configuration.md` and `apps/kuru-docs/reference/configuration.md`.
- Clarify idle unloading in `docs/architecture.md`.

## Impact

People choosing the local reviewer can distinguish idle memory use from removing the installed model. No behavior changes.
