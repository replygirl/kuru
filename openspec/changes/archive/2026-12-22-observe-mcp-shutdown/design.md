# Design

## Context

Each MCP alias serializes transport operations under one mutex. A stdio worker owns the retained root and native tree independently of the requesting future. The native APIs already observe root state and group or Job membership. A single stopwatch currently combines unrelated waits for alias state, worker reply, native quiescence and diagnostic EOF.

## Goals / Non-Goals

Let the existing owners report completion or uncertainty without multiplying delays by the number of aliases. Preserve exact ownership, redaction and independent cancellation. Do not add signal capabilities, retries, user settings, extra OS scans or a second lifecycle manager.

## Decisions

- Start alias closes concurrently. Detect missing state handoff at the mutex and observe transport settlement separately. An aggregate timer can discard useful work even after the stalled phase has cleared.
- Follow the [MCP stdio shutdown sequence](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle#shutdown) by closing input first and watching for exit. Give peers making bounded progress a chance to finish, then use Kuru's retained native termination protocol. Cancellation and protocol failure already authorize immediate owned cleanup.
- Track only irreversible evidence from existing native observations. A new PID lookup would introduce a race, and counting repeated polls or repeated signals could postpone cleanup forever.
- Use a bounded amount of pipe activity as progress. The independent worker still owns cleanup after reporting uncertainty. Raw bytes and native identity have no new public surface.

## Risks / Trade-offs

- **A command handoff or descendant stalls.** Observe each stalled phase independently, retain the owner and use the existing conservative error path.
- **A noisy peer delays shutdown.** Count only bounded new bytes and distinct native milestones. Pipe data remains independently projected before human display.
- **A caller disappears during termination.** Keep the current native worker and invocation holds through settlement. Exercise owner loss and repeated close against a real peer.

## Integration contract

The existing MCP client owns the exact alias, protocol request and transport. HTTP session deletion uses the original headers and checked endpoint. Stdio shutdown starts with the original child input and the same owned tree. A confirmed final reply requires checked completion. Incomplete evidence leaves the owner responsible. Fixtures exercise loopback dispatch and compiled peers under isolated working directories.
