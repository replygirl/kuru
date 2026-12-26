# Design

## Context

A Unix advisory lock follows an open file description. Another thread can start a child while a store operation has the file open. A close-on-exec descriptor survives in the child until image activation, so a close in the parent may leave the next operation unable to reacquire the lock. A clone of the held file reproduces this overlap without scheduling a child.

## Goals / Non-Goals

Release each short operation's exclusive lock at scope exit while retaining checked name verification and immediate refusal when another operation owns it. Leave long-lived service and memory locks, spawn serialization and user decisions alone.

## Decisions

Use a small platform guard that takes ownership only after a successful nonblocking acquisition. Verify the borrowed file with the original checked directory while the guard is live. Explicit unlock in Drop covers all early exits, including a failed verification. Retrying on contention could hide a real competing writer.

## Risks / Trade-offs

Drop cannot report a failed unlock to its caller. The descriptor still closes normally, and further attempts that see a busy lock fail closed. No retry, record mutation or authority change follows a lock error.
