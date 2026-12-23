# Design

## Context

Existing typed catalog origins and native claims can prove the workspace.
The terminal and runtime still compute their own path digests.

## Goals / Non-Goals

Keep memory ownership and disclosure separate from execution authority.
This change checks a session against the current workspace. A later launch
change prepares a new checkout when those workspaces differ.

## Decisions

- Route all ordinary scope lookups through the checked resolver. A second
  digest at the CLI would diverge for branch-only projected paths.
- Compare catalog origins over bounded pages on one cut. Limiting the search to
  the newest row would hide eligible conversations from other checkouts.
- Resolve each distinct origin once per displayed list and discard that answer
  after presentation. Retaining it as launch authority would trust stale paths.
- Reuse the driver's retained project during creation and fork. Reconstructing
  it from a display string would lose physical identity and native path bytes.

## Integration contract

Keep the session list array and add display fields. Keep machine output on
stdout, emit project messages on stderr and preserve existing prompt, permission
and workspace-trust preflight. Each operation still uses its typed memory API.

## Operational surface

Run the ordinary native CLI and terminal on the supported desktop targets
using bundled Dolt, private per-project IPC and existing connection limits.
No new bind address, container, credentials or external dependencies. Tests
use isolated local state and the deterministic demo provider.

## Risks / Trade-offs

- [Deleted or replaced workspace] → Preserve historical labels and refuse
  execution before private session reads. Keep export and fork independent.
- [Native path encoding] → Escape for terminal display while the resolver and
  persisted origin continue to use exact native names.
