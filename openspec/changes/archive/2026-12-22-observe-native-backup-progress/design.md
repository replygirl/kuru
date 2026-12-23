# Design

## Context

Copy owns a dedicated SQL connection and verification owns a separate restored stage. Their workers already stay alive until each accepted operation has an outcome or retained recovery. The attached service can deliver authenticated, coalesced progress separately from a final reply.

## Goals / Non-Goals

Keep a slow, advancing backup eligible for publication. Preserve the exact connection, job, directory, generation and caller checks. Leave ordinary writes, backup format and external arguments unchanged.

## Integration contract

The memory owner remains the only SQL caller. The pinned full Dolt fixture uses the existing `DOLT_BACKUP` sync URL procedure, independently restored image, native fsck and authenticated SQL validation. A checked numeric connection ID is held on its original open session through query cancellation and finished-command observation. The service sends only its existing strictly increasing progress count with the authenticated generation and request UUID. Exact frame classifications and the final backup result stay pinned to the current unreleased private protocol.

## Decisions

- Retain the dispatch counter explicitly on each owned worker. A global counter could let a different writer keep a stalled backup alive. Observe successful SQL rows and statements, actual output, finished stages and processed hash chunks. A repeated process-list result cannot renew a wait for the same command to finish.
- Watch growth of checked private files only during long quiet copies. Use a bounded metadata walk of the retained destination with independent maxima for file count and bytes. Repeated scans of unchanged data and shrinking or regrowing to a previous maximum convey no progress. Hashing during capture would read unconfirmed contents and add avoidable I/O.
- Use the retained platform progress token when cleaning up a child. A single deadline spanning signal, tree settlement, reap and reader completion would discard observed progress. A stalled attempt still leaves the worker responsible for the exact process.
- Complete any pending progress frame while preparation is still unpublished. A failed write cancels the same preparation. Check for ready peer departure again immediately before exclusive publication. Publishing directly inside a concurrently written progress frame would risk missing an already failed client.

## Risks / Trade-offs

- A native rename can race a sparse observation. Ignore incomplete measurements and require identity checks before crediting growth. Only the ordinary copy and inspection proofs can establish success.
- A long metadata walk could interfere with command polling. Leave the walk on the dedicated worker's blocking pool and retain the stage through that runtime's shutdown.
- Cancelling a SQL command at the silence boundary leaves the previous interval exhausted. Allow a separate bounded terminal response and require the retained connection to report idle before classifying settlement.
