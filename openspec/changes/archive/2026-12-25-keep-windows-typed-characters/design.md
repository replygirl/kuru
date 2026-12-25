# Design

## Context

The console built into Windows turns a character that the keyboard layout cannot type into Alt+numpad records, unless it is a letter or a wide character ([EventSynthesis.cpp](https://github.com/microsoft/terminal/blob/main/src/interactivity/base/EventSynthesis.cpp)). The character is only on the final Alt key-up. crossterm 0.29.0 reports it with `KeyEventKind::Release`, and `View::terminal_event` drops releases.

This is [crossterm #1185](https://github.com/crossterm-rs/crossterm/issues/1185). Its fix, #1186, was merged on 2026-12-11. No release contains it: 0.29.0 is the latest version and the one Kuru pins.

## Goals / Non-Goals

**Goals:** deliver Alt-code characters as presses, and keep every other event as it is.

**Non-Goals:** atomic paste on Windows, emoji that Windows Terminal sends as surrogate pairs (crossterm #1072), or repeats of a held key that the console merges into one record, whose count crossterm ignores.

## Decisions

- **Decide from the console record.** A crossterm release event no longer says which key was released. Accepting a release that has no matching press would add characters: releasing Shift before a letter changes the letter's release, and Windows Terminal reports a dead key such as `´` with only a release (read from its source, `Terminal::SendKeyEvent`).
- **Read events on one path.** crossterm's `EventStream` reads records on its own thread, so nothing could look at a record first. On Windows, Kuru uses its own stream. A thread only waits for input. Each poll looks at the next record and then lets crossterm read that one record. If the record was an Alt key-up with a character, the event becomes a press.
- **Rely on one record per zero-timeout poll.** crossterm 0.29.0 returns after reading a single record when the timeout is zero (its #1183). The exact version pin holds this, and the native tests would catch a change.
- **Do not vendor or patch crossterm.** That adds 47 source files, or replaces an exact release pin with a git revision.
- **Remove this when crossterm is upgraded** to a release containing #1186. `EventStream` can then serve Windows again.

## Integration contract

`kuru-platform` owns the console handle, the wait and the look at the next record. `kuru-tui` owns the stream and the change from release to press. Dropping the stream stops and joins the waiting thread, so an external editor gets the console to itself.

## Operational surface

Windows x64 and Windows on Arm, in any host that uses the console built into Windows: its classic window and programs that open a pseudoconsole through it, as the native tests do. Current Windows Terminal builds send these characters as ordinary keys (`Feature_UseNumpadEventsForClipboardInput` is off there), and must keep working. No new process, secret, address or dependency.

## Risks / Trade-offs

- [A new stream carries all Windows input] → The existing ConPTY tests for editing, mouse, focus, resizing and the external editor run against it.
