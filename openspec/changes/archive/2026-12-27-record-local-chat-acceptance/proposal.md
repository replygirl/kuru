# Proposal

## Why

The compatibility guide describes simulations and says the Chat Completions adapter has never been checked with a live server. The documented opt-in test now has a result on a local Ollama server.

## What Changes

- Correct the live-test status in `apps/kuru-docs/guide/authentication.md` for users choosing a model.
- Update `docs/protocols.md` with the observed server and model versions, the fresh file proof and the limits of that evidence.

## Impact

People choosing a local model can distinguish a tested configuration from the protocol fixtures. No code or setup changes.
