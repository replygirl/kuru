# Proposal

## Why

A person may want the roles of two frameworks with one rule for who speaks and another for what actors remember. Checking each framework in isolation cannot detect a shared identity, a missing speaker or incompatible memory locations in their union.

## What Changes

Add a pure, bounded resolver for multi-member declarations. It accounts for member contributions and explicit precedence, checks identity and memory decisions together, and returns the existing mode profile. Exercise that profile through runtime test injection before adding selection, storage and file forms.

## Capabilities

### New Capabilities

### Modified Capabilities

- `mode-policy-contract` — resolve combined contributions under one verifiable policy contract.

## Impact

The core policy and version code, its contract tests, runtime test fixtures and architecture notes change. Production selection, standalone definitions, protocols and storage remain compatible. No provider, dependencies or tools are added.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior — speaker and visibility decisions in a scripted turn
