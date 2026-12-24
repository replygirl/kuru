# Proposal

## Why

Parts can already keep private notes and share explicitly named stores. A person needs one place to check which facts, preferences and standing requests follow them across the projects they enable, who supplied them and how to change or remove them.

## What Changes

- Add an identity-owned profile with bounded pages, stable numbers, attributed entries and explicit human corrections and removals.
- Give modes separate profile readers and direct writers. Allow a mode to admit sourced suggestions from its eligible readers and to show only confirmed entries. Leave the existing modes unchanged.
- Keep suggestions out of requests until the person confirms a reviewed change. Recheck the recipient, permissions, selected identity and revision.
- Expose provider-free personal maintenance and a private review screen. Document sharing, revisions, omissions and backup boundaries.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `personal-memory` — independent profile records, approvals, maintenance and recovery.
- `mode-visibility-memory` — explicit read, write and proposal authority.
- `peer-cognition` — attributed actions, bounded prompt material and consent during dispatch.

## Impact

BREAKING for an older private memory owner. The client and service advance to 2.24. Records use the existing personal messages and transaction machinery, with no physical schema change. Affected packages are kuru-core, kuru-memory, kuru-runtime and the terminal app, with contributor and public docs.

## Surfaces

- [x] interactive — personal profile commands and private review
- [ ] deploy
- [x] integration — embedded Dolt and the managed personal store
- [x] agent-behavior — explicitly granted profile reads, writes and suggestions
