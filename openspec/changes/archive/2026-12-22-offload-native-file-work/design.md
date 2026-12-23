# Design

## Context

The connector already admits independent reads into bounded waves. Its serial path shares permission and root validation but currently executes filesystem operations inline. The turn can abandon an in-progress future when cancelled. Logging callbacks execute on the emitting thread. Repository Clippy bans intentionally apply to every scope, including synchronous helpers.

## Goals / Non-Goals

Keep the same request identities and projected results. Limit scheduling changes to isolating blocking work. Keep fixed-duration policy, tool classification, panic handling and protocol changes outside this change.

## Decisions

- Keep permission prompts and nested instruction review on the async side. Move the checked filesystem operations as units with owned arguments, retained handles and ordered settlement. Moving the whole dispatch, including prompts, to a blocking runtime would complicate cancellation and consume a worker while waiting for the user.
- Keep the worker accountable through explicit cancellation and abandoned-turn recovery. A dropped join future alone leaves blocking work running after a reported outcome.
- Use one bounded, ordered writer for the ring and drain before releasing ownership. One task per record could reorder rotations and retain an unbounded backlog.
- Move hot authentication reads off the polling thread. Preserve the separate owner of refresh and publication, including lock continuity through rotation.
- Scan Rust syntax once across targets in the delivery package. A global Clippy method ban would require exceptions in every synchronous file helper and test. Match listed calls in async contexts with a one-statement reason. Document the limits of a source-level check.
- Review startup, exclusive maintenance, private IPC and launch-adjacent checks separately. Splitting check/use pairs across suspension points can weaken identity or ownership guarantees.

## Risks / Trade-offs

- **Cancelled work could outlive a turn.** Gate a real mutation, cancel, then prove the turn and checkpoint settle only after release.
- **A slow sink could block progress or leak memory.** Bound in-flight diagnostic bytes and test the final drain, rotation and failure paths.
- **Text matching could hide a new call.** Parse Rust scopes and statements, exercise Windows-only syntax on the host and document where manual review remains necessary.

## Operational surface

The local terminal command retains its existing memory leases, tool-root checks, configuration and system credential facility on each supported host. One in-process worker owns the existing diagnostic ring during a runtime command. There are no changes to listener bindings, packaging, binaries, required secrets or provider limits. A scripted provider and terminal test backend can exercise responsiveness without network access.

## Blocking call audit

The audit groups sites with the same execution and lifetime contract. Source checks on retained calls give the exact statement and reason. This covers shipped paths in the five crates, including synchronous helpers reached from async entry points.

| Area | Disposition |
|---|---|
| Connector native tools | Move permission target and root checks, capture, discovery, search, paged and projected reads, listing, mutation, undo and checkpoint access to owned file workers. Preserve the existing bounded parallel wave and native handle budget. |
| Permission and instruction authority | Move grant-store access, nested directory and skill capture off the poller. Keep the generation-checked publication indivisible with installation of the active snapshot. Foreground questions remain async. |
| Credentials and connector caches | Isolate subscription record reads, including status and login capture. Preserve the dedicated refresh owner and the native MCP store and cache workers. The tool host also drains MCP lock creation and final verification. Lock polling yields between attempts. |
| Shell, hook, RPC and supervisor launch | Keep identity checks and handoff adjacent to native process creation. Owned process workers, capture tasks and delayed cleanup retain the original handles. |
| Runtime | Use async canonicalization for workspace selection and checked memory driver project names. Bind the host once at admission. Drain connector workers before interruption recovery and preserve the current actor, memory and external process barriers. |
| App entry, doctor and export | Move bounded project-local capture off the poller and keep the final generation check adjacent to admission. Use async legacy metadata and Windows source canonicalization. Other configuration, trust, session selection, diagnostics setup, private export spool and installation checks run during single-command startup, inspection or exclusive maintenance. Terminal raw mode and frame writes stay with the terminal owner. |
| Diagnostic ring | Isolate disk writes and rotation on one ordered worker. Bound queued record bytes by the ring size. Drain after the final observations and before the project writer lease ends. |
| Memory provisioning and creation | Retain existing extraction, legacy import and physical copy workers. Short directory checks keep lifecycle locks with their checked targets during startup, template publication, quarantine and recovery. |
| Memory backup and purge | Hash the captured backup image, write its manifest and check both on a joined native worker so the live service can still serve other sessions. Retain the checked image and stage until the worker settles. Keep publication, standalone verification, restore and purge with their original owners under checked source, stage or lifecycle identities. |
| Memory service and platform IPC | Socket identity, peer checks, native lock transitions and endpoint publication stay adjacent to the original handle operations. The shared native spawn lock never crosses an await. |
