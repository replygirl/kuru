# Proposal

## Why

Parts can search a project as text but cannot ask its installed language servers where a symbol is defined, what its type is or which new warnings an edit introduced. The user needs control over these processes, their inputs and the results shared with each part.

## What Changes

- Add explicit language server commands matched by extension and checked under workspace trust. Start an owned process lazily on an authorized file and close it with its owner.
- Expose a native language tool with diagnostics, definitions, references, implementations, type information and document symbols. Apply tool and file permissions and redact results at the existing execution boundary.
- Report new errors and warnings alongside successful file edits when code intelligence is configured and allowed. Surface diagnostic limitations separately from edit success.

## Capabilities

### New Capabilities

- `language-servers` covers owned stdio sessions, navigation, diagnostics and denied-file filtering.

### Modified Capabilities

- `configuration-schema` defines opt-in command and extension maps.
- `workspace-trust` binds configured server process authority.
- `verified-file-edits` reports diagnostics alongside an applied change.

## Impact

Core configuration, trust and permission data, connector RPC lifecycle and file tools, runtime catalog, CLI help and errors, user guides, published schema and native fixtures. Reuse pinned Taplo in tests only. No new installation dependency, server download, automatic edits, extra memory schema or private protocol change.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
