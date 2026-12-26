# Proposal

## Why

A build or development server can outlast the turn that launched it. People need a way to carry on working, see new output and stop the whole command tree without losing session ownership or granting one part access to another's work.

## What Changes

- Offer three distinct native tools for an acting part to start an authorized shell command, poll its output or stop it using an opaque session handle.
- Keep a bounded set of native process owners and per-reader redacted output positions across turns. Cancel every owner on loss or release of the session and retain any uncertain cleanup.
- Apply the current mode's existing independent output and takeover declarations. A shell denial revokes part access. Provide local terminal operations to list, inspect and stop jobs in any mode.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` adds checked session jobs with bounded, redacted output and native cleanup.
- `mode-policy-dispatch` enforces the initiating part's authority and independent peer grants.
- `interactive-composer` exposes session job inspection and stopping in the local terminal.

## Impact

Core permission vocabulary and published schema, connector shell and tool dispatch, runtime session and turn boundaries, interactive commands, tests and user documentation. No process identifier, live handle registry or command output queue in the memory service. No new shell backend, operating-system confinement policy, model workers, gateway commands, private wire changes or external services.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
