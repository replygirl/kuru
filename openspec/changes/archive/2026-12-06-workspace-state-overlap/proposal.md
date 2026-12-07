# Proposal

## Why

Kuru currently refuses to open a workspace whose directory contains its data.
This makes ordinary launch behavior depend on where the application's private
files happen to live.

## What Changes

- Retain the directory the user opened as the workspace and project identity.
- Exclude Kuru's private data from workspace file tools and automatic
  configuration and prompt sources, regardless of the workspace's location.
- Keep internal access to approvals, authentication, memory, and other state
  on the existing checked storage paths.

## Capabilities

### New Capabilities

### Modified Capabilities

- `chat-harness` keeps the selected directory as the durable workspace.
- `workspace-trust` excludes private state from workspace access and source capture.
- `verified-file-edits` keeps recovery receipts private independently of the workspace location.

## Impact

The CLI, native file tools, workspace source discovery and checked state
constructors share one private data boundary. Existing project identities,
data locations and on-disk formats are preserved.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
