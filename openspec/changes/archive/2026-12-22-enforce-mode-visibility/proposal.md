# Proposal

## Why

A speaking part can currently learn every peer's identity and receive contributions without a visibility decision. Private memory access still depends on a caller supplying the correct string, leaving a second path around a mode's source selection.

## What Changes

Resolve each actor's admissible memory, declared shared stores, peer knowledge and deliveries from validated mode data and recorded state. Bind part operations to an opaque namespace capability. Show the person a content-free reason for each withheld source or interaction. Keep the four built-in profiles equivalent to their approved fixtures.

## Capabilities

### New Capabilities

### Modified Capabilities

- `mode-visibility-memory` — Checked per-request memory authority, named store access, peer knowledge, flow restrictions and human-only withholding evidence.

## Impact

Changes the mode declarations in kuru-core, part access in kuru-memory, request assembly, peer routing, tool delivery and compaction in kuru-runtime, and the event presentation in kuru-tui. Adds real Dolt fixtures and updates architecture and verification guidance. No new dependencies, shipped modes, database grants, migrations or tool permissions.

## Surfaces

- [x] interactive — Withholding notices in person-facing turn activity.
- [ ] deploy — Existing processes and CI.
- [ ] integration — Existing provider and memory protocols.
- [x] agent-behavior — Context and peer information are selected before dispatch.
