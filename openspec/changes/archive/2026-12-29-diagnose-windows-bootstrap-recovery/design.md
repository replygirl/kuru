# Design

## Context

The crash fixture writes its checkpoint to stdout after the original file moves. Reading only stdout loses the child's error on early exit and can block a writer on stderr. The installer captures the native move error immediately, but stock PowerShell shows the outer exception message. These are distinct diagnostic gaps. The two observed failures alone do not establish why either operation failed.

## Decisions

- Keep the live child, the exact `old_moved` checkpoint and its native process ownership. Drain stderr concurrently with a bounded retained prefix. On checkpoint failure include the child result and diagnostic after bounded cleanup.
- Reuse the saved native code on failed moves, even after reconciliation calls other native APIs. Keep existing outcome messages, uncertain publication handling and the nested exception. Never attribute a failed move to sharing without evidence.
- Check the fixture's execution marker only when requested, reading the fixed suffix from the current executable. Keep all actual updater digest and size checks intact.

## Operational surface

A temporary same-repository PR check may use the hosted Windows 11 ARM64 runner and the pinned Rust toolchain to exercise real Windows files, a compiled native fixture and stock PowerShell. It needs only read access, no new secrets, network listeners or publication. The final workflow remains unchanged.

## Risks / Trade-offs

A diagnostic cannot rule out intermittent file contention. Use a deliberate early child failure and a held destination for deterministic negative checks, plus repeated unmodified recovery scenarios. Do not retry the operation, relax an assertion, or classify a rerun as evidence of a cause.
