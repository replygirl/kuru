# Design

## Context

Transcript navigation retains a small public window and places live rows near their original anchors. Counting identical text across a different history window cannot identify which interruption belongs to this turn. An anonymous local row also survives installation of the matching stored row.

## Decisions

Use the selected public turn and terminal slot to identify the interruption. Preserve the current reading position and the existing replacement semantics for named replies. Bound reads to the latest public evidence and leave settlement and retry authority with the runtime.

## Operational surface

The existing interactive `kuru` command and `kuru --plain` use the same selected session on supported hosts. Tests use an isolated PTY, a synthetic token, a loopback provider and temporary project stores. The fix introduces no service, credential or platform requirement.

## Risks / Trade-offs

Equal text can belong to distinct turns or a speaker. A pending retry can retain an earlier interruption ahead of its answer. Check these separately, including the incremental reader used by `--plain`.
