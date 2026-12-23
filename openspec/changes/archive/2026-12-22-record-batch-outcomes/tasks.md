# Tasks

## 1. Tool outcomes and cancellation

- [x] 1.1 Give parallel reads separate cancellation signals and typed stopped results, and expose a scoped runtime cancellation handle. Verify completion races and stale selection with controlled gates.
- [x] 1.2 Persist per-call results for accepted proposals and close outstanding work on checked interruption. Verify private session isolation, post-write checkpoint visibility and exactly-once ordered continuation against the embedded engine.
- [x] 1.3 Distinguish uncertain external effects from clean cancellation. Verify interrupted native shell and MCP fixtures, cleanup and absence of replay.

## 2. User-facing reporting

- [x] 2.1 Add the selected-card stop action and distinct outcome labels. Verify a partial wave in a real terminal and stale-selection behavior.
- [x] 2.2 Preserve successful Run JSON and expose safe per-call interruption outcomes. Verify signal, redaction and output behavior.
- [x] 2.3 Update tool and interface documentation and run the docs checks.

## 3. Integration

- [x] 3.1 Run affected granular checks, review observed evidence and validate the change before archiving.
