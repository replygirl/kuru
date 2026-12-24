# Design

## Context

The session driver retains the verified workspace and its project. Memory
inspection already attaches to a running owner or uses a local read-only
open when the owner is absent.

## Goals / Non-Goals

Expose the discovery boundary in the proposal without giving the terminal
access to parent writers or delivering any new actor inputs.

## Decisions

- Walk the project path, keeping the corresponding actual workspace for
  checked service admission. Walking the tool root alone would expose the
  wrong stores in a linked checkout.
- Bind the stop setting to the canonical project scope outside the store.
  A database setting would miss empty directories and an ordinary config
  key could give a repository control over the person's choice.
- Probe each identified instance through a private reader and close it
  before returning. Waiting for a maintenance permit could block unrelated
  directories and keeping the reader could delay opening a parent later.

## Integration contract

Recheck the project and private data root, inspect bounded activation and
identity records and pin the expected instance on open. Use the bundled
engine defaults for local inspection. Existing enabled service owners and
the startup lock govern admission. Preserve ordinary writable, historical
inspection and recovery paths.

## Operational surface

Both forms accept no argument for inspection, `stop` to exclude directories
higher than the current project and `allow` to clear its stop. Display
escaped paths, readable or omitted status and an applicable boundary.
The CLI performs fixed inspection without loading workspace configuration.
The terminal accepts changes only when idle.

## Risks / Trade-offs

- [Changed names] → Check worktree records and store identities again before
  reading. Surface an unavailable parent when the check fails.
- [Slow cold databases] → Limit SQL probes to explicit inspection in this
  change. Discovery alone uses the existing private records.
- [Malformed private choice] → End discovery at that directory with a
  diagnosis and refuse to overwrite unknown settings.
