# Design

## Context

The verified file stays available during replacement. A cached reviewer checks identity and can legitimately see that file. The terminal's download job and its preferences session have different lifetimes.

## Decisions

Suspend the reviewer shared by the terminal and its admitted turns before starting a model change. Keep it suspended through completion handling. Existing settings generation changes invalidate pending decisions. Cancellation belongs to the transfer owner and remains usable after a preference conflict.

## Operational surface

Rich and plain terminals control a single transfer at a time. The existing in-process CPU reviewer, model revision, fixed download endpoints and private files stay unchanged. No listeners, additional credentials or new binaries are involved.

## Risks / Trade-offs

A failed or canceled reinstall preserves the old verified file. Once the terminal handles the outcome, a later review must still pass the ordinary file and policy checks. A paused local reviewer cannot switch to a cloud service.
