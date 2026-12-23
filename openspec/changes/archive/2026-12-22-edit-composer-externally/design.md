# Design

## Context

The CLI already retains a checked private data directory excluded from file tools. The composer keeps canonical text separately from paste display spans and edit history. Only the interactive CLI has both a live terminal guard and the retained directory.

## Goals / Non-Goals

Keep one reversible draft owner and a single handoff. Shell escapes and prompts use separate dispatch. Background editors that return immediately cannot indicate when a person is done.

## Decisions

- Handle a direct idle key at terminal input, where the app can release its stream. Routing a slash command would expose launch authority through other input paths.
- Use an exclusive private child of the retained data directory. A generic temporary path could lie inside the project. Accept a checked regular replacement because editors commonly save by renaming. A byte limit and UTF-8 check precede a single composer edit.
- Suspend the existing terminal guard and rebuild its stream after restoration. Leaving a reader live could consume editor keys. Keep native launch, waits and cleanup on a blocking worker so unrelated runtime services continue.
- Split arguments directly with platform quoting. Evaluating the environment value as shell source would introduce redirection and expansion. Native attachment stays behind the existing process boundary.

## Operational surface

A successful save stays local until explicit submission. Ctrl+O has no effect during work or another input mode. Display a short outcome without draft bytes, paths or configured command text. Cleanup covers temporary siblings such as editor backups.

## Integration contract

The user supplies a foreground program and any wait flag needed for a graphical editor. Kuru appends a file argument. Unix transfers foreground control to the retained child group. Windows uses inherited console handles in its owned Job. Terminal restoration and full repaint apply on errors too.

## Risks / Trade-offs

- [Editor reads before foreground transfer] → Resume a stopped owned child safely and reclaim the terminal before returning.
- [Editor changes a file or terminal mode unexpectedly] → Verify the saved file independently, restore captured modes and reject uncertain imports. The selected editor remains a trusted user program with its own configuration and history.
