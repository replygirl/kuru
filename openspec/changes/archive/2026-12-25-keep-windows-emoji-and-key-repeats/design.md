# Design

## Context

`ConsoleInput` in `kuru-platform` already looks at each record before crossterm reads it.

**Emoji.** Windows Terminal sends both UTF-16 halves of an emoji with a key-down and a key-up. crossterm 0.29.0 pairs any two halves in order, so it pairs each half with its own release and drops both. This is [crossterm #1072](https://github.com/crossterm-rs/crossterm/issues/1072), fixed by #1073 and not yet released. The classic console sends an emoji as Alt codes, which crossterm pairs correctly.

**Held keys.** The console stores a repeated press by raising `wRepeatCount` on the last queued record ([inputBuffer.cpp](https://github.com/microsoft/terminal/blob/main/src/host/inputBuffer.cpp), `_CoalesceEvent`). crossterm reports one press for that record. I found no crossterm issue for this.

## Goals / Non-Goals

**Goals:** deliver every character and every press that the console reports.

**Non-Goals:** atomic paste on Windows, or limiting how fast held keys act.

## Decisions

- **Remove the release of half a character** before crossterm sees it. It carries nothing that the press did not.
- **Fix the count before reading it.** The console merges only into the last queued record. When a press is last, Kuru first appends a menu record, which Microsoft documents as one that applications should ignore. The press can no longer change, so its count is final. crossterm then reads the press and Kuru removes the menu record. Reading the count alone would lose a repeat that arrives in between.
- **Do without the menu record where writing is refused.** The console host denies input writes to a client with a restricted token or a lower integrity level than its own ([ProcessPolicy.cpp](https://github.com/microsoft/terminal/blob/main/src/server/ProcessPolicy.cpp)), but lets it look and read. Kuru then uses the count it has already seen. Other errors still end the read.
- **Open `CONIN$` for reading and writing,** as crossterm does. Standard input can be the same console without write access, as in `kuru < CONIN$`.
- **Deliver repeats as presses,** one at a time, as crossterm already does for repeats that were not merged.
- **Keep one reader.** Every look, removal and crossterm read happens inside one call, on whichever thread polls the stream, against the same console input buffer. The waiting thread never reads. Focus, mouse and resize records stay in order because each call handles only the first record.

## Operational surface

Windows x64 and Windows on Arm, in the classic console and Windows Terminal. No new process, secret, address, dependency or timer.

## Integration contract

Remove the half-character rule together with the Alt-code rule, once Kuru pins a crossterm release that contains #1073 and #1186. The repeat count must stay until crossterm reports it.

## Risks / Trade-offs

- [A process that stops between the two steps leaves a menu record in the console] → Other programs ignore it.
- [A repeat arrives while its press is read, in a console that refuses writes] → That one repeat can be lost. Before this change, every merged repeat was.
- [Extra console calls for each press] → They happen only when a press is the last record, so a paste is not slowed.
