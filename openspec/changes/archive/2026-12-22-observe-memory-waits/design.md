# Design

## Context

The elected client has a handle to its independently running owner. The owner sees the authenticated token only if that client finishes startup. Another client can attach first. An owner with no client therefore cannot infer starter loss from its current attachment count. The existing dream lease and actor mailboxes already report release and settlement.

## Goals / Non-Goals

Observe departure without adding a daemon, permanent file, polling task or new authority. Keep existing cancellation, owner-loss, protocol silence and stale-write protections. This change classifies the wider application but leaves unrelated durations to their owning changes.

## Decisions

- Launch the elected owner with one private standard-input pipe. The starter owns the only writer through readiness. Closing the writer covers caller cancellation, normal completion and process death. Looking up a numeric PID would race reuse and provide no evidence that this startup request was still waiting.
- Watch pipe EOF outside Tokio's blocking pool so a silent peer cannot delay runtime shutdown. Only consult that observation while the owner has no attachment tasks. A busy client or accepted request already owns a stronger lifetime. Keep the post-publication silence bound for an unresponsive starter and legacy launches.
- Await the existing lease and per-worker acknowledgement directly. Keep each managed lease attempt behind the authenticated transport's reply checks. A second aggregate timeout cannot distinguish a failed channel from a progressing operation. Never reclaim a live lease on elapsed time.
- Record the audit in this change's design. A source scanner would miss derived policy durations, confuse test fixtures with shipped work and impose a recurring gate on unrelated changes.

## Risks / Trade-offs

- [Inherited pipe keeps the starter alive] → preserve platform spawn serialization, explicit Windows handles, null stdout and independent child lifetime. Release the writer before handing the process to the background reaper.
- [Starter departure races an accepted request] → a joined empty attachment set is the retirement boundary. Exercise a connected peer after writer closure.
- [Stall hidden by an unbounded wait] → preserve explicit cancellation, transport silence errors and worker channel failures. The owner retains connection-bound exclusion through a live holder's work. The waiter never guesses a transfer of ownership.

## Operational surface

Only elected same-executable starts opt into a private starter channel. Legacy startup arguments remain valid. No additional endpoint, permission, background agent or persistent state is created. Existing engine ownership, lifecycle locks and cleanup order remain authoritative.

## Shipped duration inventory

Review baseline `b145e548` on 2026-12-22. Paths below are relative to
`packages/kuru-<area>/src/`, except terminal paths under `apps/kuru-tui/src/`
and the two named installer files. Grouped rows share an observation. Reviewed
duration constructors, timeout and deadline calls, derived budgets, clock
comparisons, bare millisecond and expiry policies, native waits and shell
flags. Tests, CI, build-input preparation, release tooling, profiling and
test support are outside this inventory. Core configuration is included where
it supplies a duration. Archive parsing and source-entry forwarding add none.

**Changed** marks work verified by this change. **Silence** means no change at
a named boundary. **Policy** is externally selected behavior, expiry or
freshness. **Pacing** and **display** cannot decide a work result. **Review**
identifies aggregate limits or cleanup waits that need their own changes.
The final column is the observable check for each classification. It names
probes, including those still required, without claiming a pass. See the
verification ledger for the checks executed on this branch.

### Actor, terminal and application waits

| Site | Baseline | Classification and observation |
| --- | --- | --- |
| Runtime `engine.rs` aborted turn and owner loss | 30 s | Changed. Delayed FIFO acknowledgement retains the previous driver. Releasing it lets selection or checked recovery continue. |
| Runtime `actor.rs`, connectors `providers.rs`, `lib.rs` | 600 s operation, 300 s idle | Separate completion work (P2-55). A stream with fresh events continues. A silent stream ends. |
| Runtime `server.rs` inbound A2A | 600 s turn, 35 s settlement | Separate inbound work (P2-55). A progressing turn finishes, a disconnected caller cancels, and accepted work settles. |
| Runtime `engine.rs` metadata fallback | 30 s | Pacing of the next listing after failure. Concurrent metadata lookups share a fallback and one subsequent retry. |
| Runtime `dream.rs`, terminal `exit_dream/{control,launch}.rs` | No aggregate since P2-54, 5 s control exchange and Windows failed-worker exit observation | Separate shutdown work. A held provider can outlive foreground exit. Review partial private proof reads and child reap. Lost acknowledgement never proves cleanup. |
| Terminal `cli.rs` selected candidate recovery | 35 s, 100 ms poll | Review. Report the exact abandonment receipt, confirmed non-execution or uncertainty. Elapsed time cannot settle a lost reply. |
| Terminal `authentication.rs`, platform `windows/browser.rs` | 3 s | Browser handoff silence. The captured opener can exit or report failure. A retained desktop application must stay outside owned cleanup. |
| Terminal `ui.rs` and rendering | 25/100 ms polls, 80 ms preview and busy, 250 ms ambient, 1 s elapsed display, 5 s notice | Display and pacing. Clock advancement changes the frame or notice, never provider or memory outcomes. |

### Memory

| Site | Baseline | Classification and observation |
| --- | --- | --- |
| `facade.rs` dream lease | 660 s, 100 ms retry | Changed. A held local lease survives a 661 s clock advance. The managed owner grants only after release and a closed waiter cannot acquire. |
| `service.rs`, core `config.rs` first attachment | Startup seconds (default 30, range 1–300) from publication | Changed. Private pipe closure retires an empty owner. Empty after starter silence still closes. Active clients and accepted work retain the service. |
| `service.rs`, core `config.rs` legacy idle | Default 30 s, 0–300 s | Inert since P2-53. Compare final detach with 0 and 300. Neither setting keeps an idle service alive. |
| `service.rs`, `service/activity.rs` elected starter | Same configured window, 10 ms readiness poll, 100/250 ms record spacing | Silence plus pacing. Only new tagged stages or completed units renew the window. A stalled owner fails naming its stage. |
| `service.rs`, `store.rs`, `store/purge.rs`, `server.rs` election, inspection, lifecycle and maintenance | Configured window or larger close allowance, 10/20/25/100 ms polls | Review cross-stage totals. An unchanged held authority can refuse a wait. Actual release permits acquisition. Polls do not confer authority. |
| `service.rs` owner lock recheck and Windows reap | 35 s accept wakeup, 3600 s repeated wait | Pacing. Live attachments survive rechecks. Reaping ends on handle exit or observation error. |
| `service.rs`, `service/rpc.rs` private IPC | 5 s handshake, 35 s operation, 30 s handler, 5 s reply margin, 2 s probe | Review frame and operation totals. Require hello, payload, response and operation progress. A stalled frame ends. A lost mutation reply remains uncertain. |
| `store.rs`, `store/*`, `pool.rs`, `server.rs` SQL | 30 s query and pool ceiling, 2 s slow acquire log, 30 s idle pool recycling | Statement or row silence where one response is pending. Review shared transaction, scan and migration deadlines. Slow acquisition logs only. Idle pool recycling cannot close an active lease. |
| `server.rs` supervisor and engine start | Configured window plus 2 s transport, 5 s startup exchange, 2 s opening pool floor, 250/400 ms connection attempts | Review aggregate startup. Authenticate and verify the directory before use. Retry only failed startup probes. A progressing stage must not lose its next step. |
| `server.rs` Dolt listener | 1 s max connection wait, read at least 30 s or configured startup, 5 s write | Engine transport silence and saturation. A stalled client disconnects without deciding a receipt. |
| `server.rs`, `engine.rs` cleanup | 8 s drain or graceful stop, 3 s termination observation, 13 s reap including transport, 32 s derived close, 1 s warning margin and log drain | Review aggregate shutdown and log capture. An unconfirmed exit retains its exact process and directory. A warning never grants authority. |
| `migration.rs` legacy SQLite | 30 s snapshot stall, 5 s busy, 10 ms stepping retry, 30 s inventory and scope | Snapshot and lock silence. Review whole-read caps. Verify continuing batches, stalled writer refusal, unchanged source and exact scope. |
| `provision.rs`, `files.rs`, `store/creation_template.rs` | 180 s cache lock, 15 s version probe, 2 s publication or cleanup with 20 ms retries, 10 ms sweep check, 25 ms lock polling | Review probe lifetime. Other retries observe unchanged exclusion or the same checked access refusal. Verify released lock, persistent denial, changed identity and retained stage. A sweep skips a busy store. |
| `backup.rs`, `backup/{capture,native}.rs`, `service/rpc.rs` | 4 h SQL, native and client reply, 30 s validation launch, 13 s cleanup, 10 ms observation | Review aggregate work and cleanup. Progressing copy and validation should complete. Lost native ownership must preserve the permit and stage. |

### Connectors and core

| Site | Baseline | Classification and observation |
| --- | --- | --- |
| `providers.rs`, `providers/{canary,diagnostics}.rs`, `auth.rs`, `auth/http.rs`, `lib.rs` | 10 s connect, 60 s listing or auth request, 90 s canary, 2 s diagnostic | Connect silence. Review totals against continuing catalog pages, canary events and bounded diagnostic reads. A stalled body must fail without exposing credentials. |
| `retry.rs` | 30 s single, 60 s cumulative, 500 ms and 1 s jitter bases, 1 s date rounding | Pacing for jitter and date handling. Review delay caps and outer operation deadline. Long issuer delays must respect cancellation and attempt counts. |
| `auth.rs`, `auth/{store,login}.rs` | 600 s login or expiry default, 300 s refresh skew, 5 s callback I/O and default poll, 10 ms lock poll | Policy and pacing for credential refresh, expiry and polling. Review login total and callback progress. A pending flow can be cancelled. An expired code cannot sign in. |
| `http.rs`, `mcp.rs`, `rpc.rs`, `a2a.rs` | 10 s connect, 60 s shared HTTP and request bound | Connect silence. Review enclosing MCP calls, shutdown and outbound A2A. Verify partial response progress and stalled or closed streams independently. |
| `mcp.rs`, `mcp_oauth.rs`, `mcp_credentials.rs` | 600 s browser, 5 s callback, 30 s lock with 25 ms poll, device expiry up to 3600 s, 1–60 s polling (default 5 s), 5 s slow-down steps, token life up to 31,536,000 s | Review login totals, callback inactivity and interval refusals. Observe actual issuer expiry, unchanged lock contention, pending, slowdown, denial and cancellation. |
| `web_fetch.rs` | 5 s connect, 20 s fetch | Connect silence. Review total. Observe stalled DNS or reads, redirects, continuing bounded payload and cancellation. |
| `tools.rs`, `hooks.rs`, core `config.rs` | Shell 30 s and hook 5 s defaults, each at most 120 s, total hooks 120 s default up to 600 s | Explicit per-call limit is caller policy. Review defaults and aggregate policy separately. Verify configured cancellation and a progressing command beyond the default. |
| `rpc.rs`, `process.rs`, `hooks.rs`, `tools.rs`, `unix_shell.rs`, `windows_shell.rs` | 5 s cleanup or pipe close, 10 s hook quiescence and launch anchor, 300 ms grace, 1 s stderr drain and extra acknowledgement allowance | Review cleanup totals. Verify exit, EOF, retained authority and exact reap with delayed readers or descendants. The 10/50 ms observations and retained 100 ms–1 s backoff pace rechecks. |

### Native platform, installation and updates

| Site | Baseline | Classification and observation |
| --- | --- | --- |
| Platform `unix/snapshot.rs`, `unix.rs` | 2 s helper snapshot, 10 ms sampling | Review snapshot work. A stalled helper must leave membership unobserved. Failure never authorizes reuse of a reaped numeric identity. |
| Platform `windows/{pipe,process}.rs`, `fs/windows.rs` | 5 s stdio rendezvous, 5 ms pipe poll, 10 ms process and delete polling | Rendezvous silence and pacing. Real handle readiness, pipe loss and removal decide completion. Infinite or zero-time probes observe object state. |
| Delivery `archive.rs` | 15 s connect, 30 s idle read | Silence. A stalled download reports its phase. Continuous bounded reads can complete beyond the idle period. |
| Delivery `notice.rs` | 24 h refresh, 5 min future skew, 3 s connect, 5 s request | Advisory freshness and connection silence. Review whole request. A failed or slow advisory must never fail an ordinary command. |
| Delivery `unix_source.rs`, `command.rs`, terminal `cli.rs` | 1800 s source build, 5 s cleanup, 10 ms poll. Windows wrapper 180 s fallback, 5 s wait and pipe close, 10 s diagnostic sampling | Review build and cleanup totals. Preserve real exit and failure evidence through cleanup. Sampling and polling are diagnostic or pacing. The separate Unix tooling wrapper is excluded. |
| Delivery `update.rs`, `update_budget.rs` | Windows 10 s startup, 120 s publication, 10 s cleanup | Review. Verify authenticated helper transition and exact publication after continuing image copy. Lost confirmation must preserve recovery evidence. |
| `packages/kuru-delivery/support/install.sh` and `install.ps1` | 15 s connect or stream I/O, 60 s download, copy and DEFLATE inspection | Review totals. A slow progressing verified archive can install. A stalled, corrupt or over-limit archive cannot replace a working image. |
