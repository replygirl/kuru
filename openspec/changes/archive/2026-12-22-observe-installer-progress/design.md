# Design

## Context

The single wall clock used by each transport combines connection, redirect, body transfer and local work. None of the byte, archive or response checks require that coupling. The Windows bootstrap can already observe the exact trusted recovery process through a retained handle.

## Goals / Non-Goals

**Goals:** Keep slow progressing work alive, end stalled transfers and fail invalid data before publication.

**Non-Goals:** Changing public archives, trusting an unverified binary, redesigning update handoff or adding an installer dependency.

## Decisions

- Use [curl's low speed detection](https://curl.se/docs/manpage.html#--speed-limit) with its minimum positive rate, one byte per second sustained below the floor for 60 seconds. A separate 15-second connect check detects setup without a connection. Avoid a polling shell watchdog, a second writer or signals to a PID that could have been reused.
- Keep the stock Windows synchronous response and [per-read limits](https://learn.microsoft.com/en-us/dotnet/api/system.net.httpwebrequest.readwritetimeout?view=netframework-4.8.1). Independent redirect, size, bit and output limits bound the work. A finite local archive exhausts its declared framing or fails on invalid input.
- Wait for actual trusted recovery exit. Preserve the receipt on failure. An interrupted creator cannot kill independent recovery. The updater keeps its own lease and ownership checks.

## Risks / Trade-offs

- A trickling endpoint can take a long time. The transfer must pass the transport's progress checks, and file limits still apply. Cancellation remains available.
- Native PowerShell and Windows handle behavior require Windows CI. Exercise the stock bridge there and keep immutable older-release fixtures intact.

## Operational surface

These are the existing compiler-free scripts for supported Unix and native Windows targets. No additional binary, listener, service, credential, profile mutation or release dispatch is required. Installation is into a user-writable directory.

## Integration contract

The release source still owns the manifest, exact version and target-specific assets. Preserve HTTPS-only redirects, local fixtures, status and digest checks and the existing size caps. The bootstrap owns its private staging and the checked process handle. Verified recovery is the only active helper.
