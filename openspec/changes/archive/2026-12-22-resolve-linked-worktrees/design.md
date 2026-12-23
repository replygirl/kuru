# Design

## Context

The existing service checks a digest of the native canonical project path.
The corresponding path in the main checkout can be absent while a branch is
checked out elsewhere. A path and a retained native identity serve different
purposes.

## Goals / Non-Goals

**Goals:** Produce a checked pair of memory and workspace paths and a compact
workspace origin for a later session catalog change.

**Non-Goals:** No alteration of storage selection, session admission,
repository configuration, trust, tool access or private history at this stage.

## Decisions

- Resolve only the closest marker. Searching past a nested clone or submodule
  would give a parent repository the wrong project identity.
- Use bounded native file reads and retained directory handles. Invoking Git
  during startup would introduce a runtime dependency and environment-specific
  repository discovery.
- Check the repository record and reverse pointer again when locating a saved
  workspace. Display paths alone can be reused, while a permanent path pin
  would reject a legitimate worktree move.
- Retain the checked existing prefix when a projected suffix is absent. Creating
  that suffix would change files outside the checkout that was opened.

## Integration contract

A Git file names a record immediately below `worktrees`. Its `commondir`
must select the record's own common repository and `gitdir` must return to
that checkout's Git file. Resolve relative records from the containing
directory. Treat unprovable layouts as independent with an explicit reason.
Use real Git to create isolated fixtures, including a bare repository and a move.

## Risks / Trade-offs

- [Reused paths] → Compare retained identities and repeat the linked lookup.
  A serialized identifier alone cannot authorize a workspace.
- [Changed projected suffix] → Recheck the existing prefix and reject
  substitutions, including links. Missing paths remain missing.
- [Ambiguous metadata] → Reject unbounded, malformed or one-sided records
  without exposing their contents.
