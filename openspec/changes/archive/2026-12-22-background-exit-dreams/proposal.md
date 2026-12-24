# Let exit dreams finish after the shell returns

## Why

A person quitting a chat currently waits for the exit dream. A 30-second shutdown limit can also discard a progressing dream. The shell should return once an independent, cancellable owner has accepted the work.

## What Changes

- Remove the runtime's aggregate exit dream timeout. Keep cancellation, provider error handling and complete cleanup.
- Hand off an eligible interactive or scripted exit dream to a single isolated invocation of the installed Kuru binary, using the captured configuration and exact session. Keep the current memory attachment until independent admission succeeds.
- Restore the terminal and identify the finishing dream on stderr with its exact `kuru cancel-dream ID` command. Never run inference in the memory owner.
- Preserve the completed journal, machine output, pre-handoff cancellation, checked session ownership and candidate publication rules.

## Capabilities

### New Capabilities

### Modified Capabilities

- `chat-harness` covers the runtime shutdown contract, background ownership, cancellation and recovery.
- `headless-run-stream` covers delivery and foreground interruption around exit dream handoff.
- `project-memory-service` covers handoff admission against one live generation without election.

## Impact

The runtime shutdown path, terminal and headless adapters, a private worker entry point, same-user IPC, connector route verification, native tests and usage documentation. Existing Kuru binaries, native process and IPC boundaries, managed memory and candidate semantics remain in use. No separate installation, daemon, scheduling service, credential transfer, new database or configuration key.

## Surfaces

- [x] interactive — quit, CLI output and cancellation
- [x] deploy — one independently launched worker per eligible exit with a private local cancellation endpoint
- [ ] integration
- [ ] agent-behavior
