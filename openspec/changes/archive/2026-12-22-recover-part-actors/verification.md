# Verification

## 1. Sustained session capacity [critical]

- [x] 1.1 @integration (agent) Saturate two sessions of one real embedded project across mixed turns -> The baseline macOS `concurrent_sessions_saturate_independently_across_mixed_turns` passed. Each of 12 paired turns held two and three simultaneous provider calls respectively before either session could release one. Both ended each turn with all permits available and no queued calls.
- [~] 1.2 @runtime (agent) Run the load fixture on Linux and Windows -> defer: native CI owns Linux and Windows runs. macOS ran the same unguarded Rust fixture before and after recovery.

## 2. Recovery and interrupted work [critical]

- [x] 2.1 @integration (agent) End part and relationship workers and address them again -> macOS actor recovery fixtures preserved each identity, roster and private history. Four losses produced exactly three replacements, one exhaustion and an explicit refusal. Other peers still answered with the exhausted identity focused.
- [x] 2.2 @integration (agent) Exercise abort, owner loss and shutdown after worker termination -> dropped-turn recovery admitted the next request, shutdown joined an ended worker and the managed lost-checkpoint fixture recovered the exact summary without manual worker replacement or replay.
- [x] 2.3 @integration (agent) Drive provider silence and progress under a controlled clock -> only the silent call consumed a replacement. Queued peers and a longer progressing call completed. A permission answer after two windows authorized exactly one request. Stalled sizing released the permit with zero invocations. For ordinary and compaction calls a 301-second observer wait still let the answer arrive at 451 seconds, and an accounting failure retained its type at 301 seconds. The native connector idle HTTP fixture reported typed silence.
- [x] 2.4 @eval (agent) Inspect fixture provider inputs across loss and replacement -> the recovered part and relationship saw their own seeded private history. Healthy peers did not see the unavailable owner's sentinel. Failed retry preserved the single private input and incomplete usage count, and the new turn admitted exactly two fresh invocations.

## 3. Observable recovery [critical]

- [x] 3.1 @integration (agent) Round-trip events and exercise terminal and headless presentation -> completed replay retained the crash and replacement pair without redispatch. Malformed lifecycle payloads were withheld. The headless encoder retained paired statuses, removed a control byte and counted coalescing above its bounded queue.
- [x] 3.2 @regression (agent) Run affected package checks and docs verification -> macOS passed all 282 runtime tests before the observer adjustment and seven focused window, typed stall and cleanup checks afterward. Two connector tests and 18 selected TUI, CLI and real terminal tests passed. All three packages passed type checking and host and Windows-target Clippy. Formatting, managed files, docs build and content checks passed. CI owns coverage and other native platforms. No live account was used.
- [x] 3.3 @e2e (agent) Drive a real PTY through recovery and another answer -> `real_pty_actor_recovery_shows_the_loss_and_accepts_more_work` observed a completed 80-column composer frame with the stalled and recreated counts and first answer, no private draft, then a 120-column second answer with one recovery notice and clean terminal restoration.
