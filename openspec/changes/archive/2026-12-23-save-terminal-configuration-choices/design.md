# Design

## Context

The terminal can move to a different checkout. Its reviewed configuration is immutable and its mode catalog and active provider may differ from what a later launch will load. The file and live session have independent persistence mechanisms.

## Goals / Non-Goals

Keep the inspection projection unchanged. Use the existing checked editor and live selection mechanisms without activating newly discovered instructions, providers or tools.

## Decisions

- Take a fresh edit snapshot for the active retained workspace on an explicit save. Reusing the launch bytes could overwrite a prior edit in the same session. Never install that snapshot as live authority.
- Publish before switching so a failed file edit cannot alter preferences. Report each outcome. Trying to undo the file on a live failure could discard an intervening edit.
- Existing picker and slash changes keep their session behavior and report masking file or invocation settings. They never edit a file.

## Operational surface

Use the existing native terminal and checked workspace root on macOS, Linux and Windows. Test with the offline demo provider and private fixture state. No listener or real secret is needed.

Discover the form in slash help. Report the relative target, active choice or refusal, and precedence with bounded public labels. Keep plain inspection available while busy. Verify completed frames in a real terminal and a fresh launch.

## Risks / Trade-offs

The next launch can change again outside Kuru. Use actual precedence when known and state limitations on inspection failure. Keep the existing handling of invocation overrides, typed literal effort and the provider default.
