# Design

## Context

The helper performs synchronous verification, durable copies, receipt writes and renames between receipt of the request and its first acknowledgment byte. The parent currently measures the entire interval, regardless of completed work.

## Goals / Non-Goals

Let the parent observe actual progress and still fail on silence. Preserve crash recovery, cleanup, exit checks, the installed image proof and every existing receipt.

## Decisions

Use the authenticated helper connection to send a bounded progress record or a terminal acknowledgment. Count completed phase transitions and positive image I/O in a synchronous worker. A watch channel coalesces reports so slow readers cannot build a queue. Keep diagnostic stderr independent. Apply the publication silence interval between complete advancing records and keep the short frame guard on each in-flight message.

## Risks / Trade-offs

A broken parent channel must not interrupt a rename and leave the directory unlocked halfway through publication. Keep the worker and its installation lease to completion on a lost connection. Treat an unanswered publication as uncertain. A progress message cannot establish publication. A controlled duplex test uses the same message reader as the native parent.

## Operational surface

Both endpoints are the same verified Windows executable on the same machine, on x64 and arm64. The existing identity-bound private pipe carries this exchange. No new listener, external host, secrets, path disclosure or receipt version is needed. The fixed historic handoff series remains a maintainer fixture bound for older executables.
