# Proposal

## Why

A single tested change in memory still runs hundreds of unrelated embedded database fixtures. An affected-package gate took over forty minutes on a recent stack member.

## What Changes

- Select edited Rust test cases in the existing delivery-owned PR scripts and run them through the package task in `.github/workflows/pull-request.yml`.
- Keep full package runs on ambiguous selection, shared inputs, and delivery workflow changes. Exercise the selector with real merge diffs and document its limits.

## Impact

The read-only Ubuntu `ci-gate` retains the existing static checks, test tool setup, merge identity and dependency locks. Full native runs, coverage, merge groups, the release gate, hook enforcement, secrets and required check names stay unchanged.

## Surfaces

- [ ] interactive — no user interface
- [x] deploy — PR execution
- [ ] integration — no new external interface
- [ ] agent-behavior — no model effect
