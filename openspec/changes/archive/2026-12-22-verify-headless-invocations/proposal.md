# Proposal

## Why

Windows child process groups receive a targeted Ctrl+Break, but the headless
listener currently handles only Ctrl+C. A group interruption can therefore
skip the documented settlement path and exit status. Existing Unix and
Windows fixtures also exercise different combinations of input, output
and exact retry, leaving gaps in the contract a script depends on.

## What Changes

- Bring isolated native Windows group interruptions through the existing
  cancellation and cleanup path, preserving Ctrl+C and Unix behavior.
- Exercise the real binary on every supported host across argument, pipe
  and combined input with plain, final JSON and streamed JSON output.
- Prove each documented exit, validation before private state, disclosure
  boundaries, completed reuse through session selection and refusal of
  uncertain replay. Count provider requests and observe actual file effects.
- Reuse the admitted session's journal decision before model discovery.
  Ordinary authentication and permission checks still run. A completed
  retry must not trigger a fresh exit dream.
- Align the command reference and any narrow headless behavior that fails
  the documented contract. Preserve existing flags and record kinds.

## Capabilities

### New Capabilities

### Modified Capabilities

- `headless-run-stream` clarifies native interruption and script contracts.

## Impact

Changes are local to the existing headless entry point, TUI test fixtures
and command references, plus checked runtime turn admission and reuse
of connector-local identity validation and the store’s public-turn ID validator.
No new output format, user option, permission
grant, process API, integration service or migration is needed.

## Surfaces

- [x] interactive — script-facing command output and status
- [ ] deploy — unchanged
- [x] integration — native pipe and process-group behavior, loopback provider
- [ ] agent-behavior — unchanged
