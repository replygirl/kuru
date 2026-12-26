# Design

## Context

The native shell already retains a platform owner, checked launch directory, bounded capture and cleanup path. The driver lends a drop-only lease to native work. The work policy declares independent grants for peers to read results and to take control.

## Goals / Non-Goals

Use the existing launch path, scoped permission check and normal actor call settlement. The proposal defines the product scope. Avoid ordinary-turn polling, database jobs and new session protocols.

## Decisions

- Give each live job its own cancellable registration using the foreground shell primitives. Keep the lease with the native worker. A detached child or remembered process number cannot prove ownership during later cleanup.
- Return after native launch. Suspend command inactivity while the background job runs. Launch and cleanup observation stay in force. Enlarging the foreground timeout would eventually kill legitimate work.
- Keep a small host table with random handles. Reclaim only confirmed terminal entries under pressure. Persisting handles into another owner would make stale work appear actionable after restart.
- Derive output windows from the same continuous redaction scanner, with separate positions for the terminal and each eligible part. Reprojecting independent chunks can split a secret between reads. Sharing a single reader would let one part consume another's output.
- Keep grant selection in the runtime and enforce it at the job table together with initiating actor, session, current mode and handle. A tool name or the possession of a handle alone cannot convey a peer grant.
- Provide an independent local reader and stop path. Routing through a model would expose data and require spending a turn simply to cancel a command.

## Risks / Trade-offs

- [Stop races with natural completion] → Prefer an observed exit outcome and wait for native ownership settlement before reporting cleanup.
- [The launch call is cancelled] → Cancel an unadopted job and retain pending cleanup. Do not initiate another process after an uncertain receipt.
- [A reader falls behind] → Preserve recent complete redacted text, expose gaps and keep status available on an empty poll.
- [Parallel service loss or session change] → Fence old handles, request cancellation across jobs and retain each native lease until cleanup.

## Operational surface

The local terminal, native process owners and foreground shell executables run on the same machine. No new listener, credentials, container, binary or architecture requirement. Use a bounded set of job records per tool host and the existing native admission limits. The terminal uses the checked current session's observer even while a turn is active.

## Integration contract

The connector consumes the checked directory, session hold and active part identity, returning a string handle, state and bounded text fields. Hooks and tool results use the native tool names. The terminal uses the same handle type with a separate local cursor. Real command fixtures and loopback providers exercise this contract. Existing journal records contain ordinary tool receipts, with no new service fields or tables.
