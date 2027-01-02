# Verification record

## Application duration review (2026-12-26)

The review covered fixed and derived deadlines, native waits, clock comparisons
and installer settings. Paths are relative to each crate's `src/`. Tests, CI and
measurement tools have separate backstops. A silence check observes the stated
operation. Expiry never grants ownership or proves an accepted effect.

### Runtime and terminal

| Source | Classification and observation |
| --- | --- |
| Runtime `engine.rs`, `dream.rs`, memory `facade.rs` | Held workers and a 661 s dream lease crossed former 30/660 s totals. Cleanup needs acknowledgement and leasing needs release. Lease retries at 100 ms and model-list fallback at 30 s are pacing. |
| Runtime `actor.rs`, `server.rs`, connectors `providers.rs`, `lib.rs` | 600 s header silence, 300 s stream or actor silence excluding observer work and scheduled retries. Advancing streams and A2A turns finished. Disconnects cancel and accepted work settles without a 35 s cutoff. |
| Terminal `cli.rs` | One typed candidate outcome replaces the 35 s loop and 100 ms poll. `selected_abandon_waits_for_proof_and_returns_uncertainty_immediately` accepted proof at 36 s and reported uncertainty immediately. |
| Terminal `exit_dream/{control,launch}.rs` | 5 s without handshake or failed Windows worker exit. Acknowledged work can outlive the foreground. |
| Terminal `ui.rs`, connectors `file_edits/diff.rs` | Display only. 25/100 ms input polls, 80/250 ms paints, 1 s counters, 5 s notices. Preview fallback limits grouping to 2 s and inline work to 75 ms. |
| Terminal `control/{endpoint,io,pixels}.rs` | A 10 s connection or transfer stall ends a handshake, image frame or output wait. Windows retries an idle accept. Ordinary input can stay idle. Partial reads survived cancellation, slow writes reached the final flush and silent peers timed out. |
| Terminal `ui.rs`, `ui/voice/jobs.rs`, `cli/sealing.rs`, platform `audio.rs` | The 200 ms animation, 16 ms voice poll and 100 ms key poll pace display and cancellation. A device that stops advancing for 5 s fails. The 100 ms playback tail drains buffered audio. Cancellation releases the device immediately. |
| Terminal `cli/gateway/{review,runner,scheduled}.rs` | Pending Telegram decisions repoll at 500 ms. Recheck authority at 2 s intervals and scheduled work once per minute. Reconnection backs off from 1 to 30 s and respects longer service minima. The controlled clock crossed a four-hour reset and stopped during a wait. |

### Memory

| Source | Classification and observation |
| --- | --- |
| Core `config.rs`, `service.rs`, `service/activity.rs` | Startup silence 1–300 s, default 30 s. Tagged advances renewed it. Starter EOF and final detach retire idle owners. The 0–300 s legacy setting is inert. Pacing uses 10/100/250 ms for readiness or records, 35 s for lock rechecks and 1 h for repeated Windows waits. |
| `service.rs`, `store.rs`, `store/purge.rs`, `server.rs`, `facade.rs` | Election, inspection and lifecycle contention use separate startup intervals and 10/20/25/100 ms polls. Maintenance allows at least 32 s per unchanged lock. Failed legacy import rechecks exact quiescence in 300 s intervals with 250 ms pacing. |
| `service.rs`, `service/rpc.rs`, `service/rpc/progress.rs` | 5 s handshake, 35 s transfer or reply silence, 30 s stalled writer, 2 s receipt probe, 1 s sampling. Fragmented frames completed. Lost readers left accepted writes owned. |
| `pool.rs`, `store.rs`, `store/*`, `server.rs` | 30 s checkout or SQL inactivity. Rows, returns and fewer active sessions renew waits. Drains sample every quarter of a silence interval, minimum 1 ms. A quiet sibling expired. 2 s warnings and 30 s idle recycling leave active transactions intact. |
| `server.rs`, `server/startup.rs` | Startup silence plus 2 s transport margin, 2 s opening floor, 5 s configuration silence, 250 ms TCP probe. Dolt allows 1 s connection saturation, ≥30 s read and 5 s write stalls. Foreign listeners failed identity checks. |
| `server.rs`, `engine.rs`, `server/log_reader.rs` | Stalls during drain or graceful stop 8 s, forced cleanup or channel close 3 s, supervisor exit 13 s, warning margin 1 s. Final readers independently detect 1 s silence. Collision retries required complete logs. |
| `migration.rs` | 30 s snapshot or read stall, 5 s locked source, 10 ms retry pacing. Progressing imports preserved committed WAL data. |
| `provision.rs`, `files.rs`, `store/creation_template.rs` | 180 s contended lock, 15 s silent probe, 10 ms quiescence check, 20/25 ms retries. Proven no-move or held-name recovery allows 2 s, shared during synchronous cancellation. Continued refusal preserves evidence. |
| `backup.rs`, `backup/{capture,native,progress}.rs` | 4 h worker inactivity plus 35 s reply margin, 30 s stalled validation start, 13 s cleanup inactivity, 10 ms polling. Image growth renewed the wait. Published output survived a lost reply. |
| `personal.rs`, `sealing.rs`, `store/seal.rs`, `service/starter.rs` | Reuse the startup inactivity setting for obtaining access or waiting on startup progress. The default is 30 s. |

### Connectors and native platform

| Source | Classification and observation |
| --- | --- |
| `providers.rs`, `providers/{canary,diagnostics}.rs`, `retry.rs` | 10 s connect, 60 s catalog and 2 s diagnostic silence. Delayed canaries completed. Jitter bases 500 ms/1 s and whole-second rounding pace retries. Two 700 s issuer delays fit the send budget. |
| `auth.rs`, `auth/{http,login,store}.rs`, terminal `authentication.rs`, platform `windows/browser.rs` | 3 s desktop silence, 600 s authorization or device fallback expiry, 300 s refresh skew, 5 s callback silence and default poll. 10 s connect, 60 s stalled transfers, lock contention or refresh dispatch grant, 10 ms polling. Accepted transfers survived grant expiry. |
| `http.rs`, `mcp.rs`, `rpc.rs`, `a2a.rs`, `web_fetch.rs` | MCP and outbound A2A use 10 s connect and 60 s I/O silence. Web fetch uses 5 s connect and 20 s DNS/read silence. Fragmented transfers completed. SSE retry delays pace resumption. |
| `mcp_oauth.rs`, `mcp_credentials.rs` | 600 s callback state, 5 s callback silence, 30 s lock contention, 25 ms polls. Issuer device timing, default 5 s interval and 5 s slowdown increments. 31,536,000 s validates token metadata. |
| `command_time.rs`, `hooks.rs`, `tools.rs`, core `config.rs` | Default hook/shell silence 5/30 s. Configured per-call limits up to 120 s and optional hook aggregate up to 600 s are explicit policy. Active commands passed defaults. |
| `native_cleanup.rs`, `rpc.rs`, `process.rs`, `{unix,windows}_shell.rs`, `hooks.rs` | 5 s stalled cleanup, 300 ms stdio exit and 1 s stderr inactivity. 10/50 ms polling and 100 ms–1 s retained-owner backoff. Actual exit and shrinking groups or Jobs advance cleanup. |
| Platform `unix.rs`, `unix/{snapshot,attached}.rs`, `windows/{pipe,process,attached}.rs`, `fs/windows.rs` | 2 s without a complete process listing. Partial membership grants no authority. 5 s stalled pipe rendezvous or Unix editor cleanup. 5/10/25 ms polling. Editing waits for child exit. |
| `providers/subscription/dictation.rs` | Uploaded audio renews the 600 s wait for response headers. Remaining response reads use the ordinary bounded provider path. |
| `lsp.rs`, `mcp/stream/listen.rs`, `mcp/content.rs` | Without a diagnostics response, 3 s of publication silence ends the evidence wait. MCP notices back off from 1 s to the 60 s I/O interval, respecting longer peer retry delays. A server-specified cache lifetime controls reuse. |
| Platform `clipboard/linux.rs`, `secret/linux.rs` | A 5 s clipboard stall ends a transfer. Poll slices of 1–50 ms let the user cancel. One Secret Service method gets 30 s to reply. |
| Platform `scheduler.rs`, `scheduler/{unix,windows}.rs` | Registration helpers provide no progress stream. Allow 30 s for their exit and poll at 20 ms on Unix. One-minute scheduler ticks provide wake-ups. Registration limits never time the check-in itself. |

### Messaging gateways

| Source in `kuru-gateway` | Classification and observation |
| --- | --- |
| `http.rs`, `discord.rs`, `slack.rs`, `telegram.rs`, `http/upload.rs` | Allow 10 s for HTTP connection setup. Discord, Slack and Telegram detect read silence at 20, 30 and 35 s. A Telegram long poll requests 20 s. Uploads detect 35 s of inactivity across the exchange. |
| `socket.rs`, `socket/progress.rs`, `slack/socket.rs` | Allow 15 s to connect. Traffic renews the 15 s upgrade, greeting and write waits. Control traffic alone cannot satisfy the greeting. Established Slack sockets probe after 45 s of silence, then allow 15 s for progress. A split greeting crossed 18 s. A stalled socket expired. |
| `discord/socket.rs` | Discord specifies a heartbeat interval of 1–120 s. Jitter spreads the first heartbeat. A missing acknowledgement at the next beat ends the link. The interval also caps a send. Resume pacing starts at 250–499 ms and doubles up to six times. |
| `wire/reply.rs` | Honor a rate limit for a rejected reply part with a 100 ms floor. A delay over two minutes declines automatic resend. The receiver still observes the service's full reconnect delay. |
| `access.rs`, `access/deliveries.rs`, `telegram/inbox.rs`, `checkins.rs` | Policy and protocol windows. Pairing codes expire in 15 min. Messages can be up to 24 h old or 5 min ahead. Telegram checks its idle cursor against 24 h of retention. The daily allowance uses UTC days and the user selects the delivery interval. |

### Delivery

| Source | Classification and observation |
| --- | --- |
| `archive.rs`, `notice.rs` | Connect/read silence 15/30 s for downloads and 3/5 s for notices. 24 h cache freshness, 5 min future skew. Slow notices completed. |
| `packages/kuru-delivery/support/install.sh` and `install.ps1` | Unix curl uses 15 s connect and 60 s below 1 byte/s. Windows uses 15 s request/stream stalls. Native curl distinguished moving and stalled transfers. |
| `command.rs`, `unix_source.rs`, terminal `cli.rs` | 1,800 s build output inactivity, 5 s stalled cleanup, 10 ms polling, 10 s diagnostic sampling. The 180 s Windows utility fallback is outside source builds. |
| `update.rs`, `update_budget.rs`, `update_channel.rs` | Allow 10 s for startup, control, parent exit and cleanup. Each completed phase or measured image transfer renews 120 s of publication silence. After parent exit or during PowerShell installer recovery, the helper polls the displaced name every 20 ms while Windows denies access after uncertain removal. After 2 s without a change, cleanup stays pending. Only verified absence permits completion. |

The archived change ledgers distinguish macOS fixtures and source review
from native Linux and Windows execution, release acceptance and live accounts.

## Native tool permissions (2026-10-08)

One bounded direct ChatGPT subscription run with `gpt-5.6-luna` / low exercised
the public interactive TUI in cmux. A single ordinary Freudian turn produced
three deliberation and three speaking completions. Both native `file_write`
calls displayed inline permission prompts with no effect while pending.
Approve-once wrote the exact synthetic bytes to `approved.txt`; deny left
`denied.txt` absent. The next requests carried the matching successful-write
and permission-denied tool-result receipts, and the final answer settled
normally. Public `/quit`, owned memory cleanup and exact terminal-setting
restoration passed. The project and memory were isolated synthetic fixtures;
fresh login was not repeated and no development tool inspected credentials.

Reported usage was 6817 input, 418 output and 230 reasoning tokens, with zero
cached input. Client estimates totaled 11,539 input tokens and observed output
payload totaled 988 bytes. The fixture caps dispatch at eight streams, input
estimates at 16,000 per request / 64,000 total, observed payload at 16 KiB and
the child at 180 seconds. These are client bounds, not a server output-token or
billing cap. An initial pane launch failed memory-template preparation because
of its inherited file-descriptor limit; it dispatched zero inference streams.
The successful launch used the same task-local 4096 limit as local tests.

The paid case in `apps/kuru-tui/tests/native_live_tools_acceptance.rs` remains
ignored by default. Its shared offline PTY flow and four guard cases passed,
as did the complete local app suite, lint and typechecking. Explicit paid
reproduction uses `mise run //apps/kuru-tui:test -- --test
native_live_tools_acceptance native_live_tools_acceptance -- --exact --ignored
--nocapture`. This run establishes the two native file-write decisions and
continuations for this model and route; it does not establish other tools,
API-key inference, every permission choice or future live behavior. Approved
shell's same-user filesystem authority remains the documented
[separate limitation](protocols.md#built-in-tools), including access to owner-only state.

## Phase 1 foundation checks (2026-09-16)

The local regression suite covers typed content and durable migration,
provider-visible streaming with settled final answers, tool approvals and
workspace-bound grants, whole-request context fit, and durable session usage.
Real HTTP, process, terminal and Dolt fixtures exercise failures and cancellation
as well as successful requests.

Four-mode parity fixtures retain the built-in roles, instructions, recipients,
speaking decisions and namespace layout. Test-only alternate profiles exercise
all six policy boundaries through actual requests and storage: rejected peer
effects, retained mandatory input, restricted optional context, private namespace
selection and candidate-safe dreaming. Permission denial, exact retry, deferred
publication and undo preserving later history remain part of the same suite.

The visibility fixtures use real Dolt and recorded requests. They compare a
reader's fit estimate before, during and after withdrawal, verify one-way store
access and inspect automatic and manual summaries for marked content. Separate
tests corrupt source selection and the receiving worker, checking for zero
provider calls and zero usage. Hidden members, roles, mail, consultation replies
and shared drafts are checked against the speaker's requests and private
history. Human activity and answer metadata are checked apart from transcript
content. Storage inspection still has broader read access than an actor.

Development fixtures replay the same declared steps with controlled time and
check that only scoped finding codes affect a plan. Real stores exercise both
stage-only and joint membership compensation, including a private staged
candidate, a moved live base and a reopened session. Request capture checks
the effect on the visibility policy before promotion and after undo.

Layout tests exercise actual Dolt moves, disconnection before commit,
archived and relationship ownership, signed note sequences and prior revisions.
The service fixture revises one note and checks its wording and active layout
after a remapped restore. Recorded provider requests cover compaction,
visibility and the first request after a revision. The same tests run on the
native test platforms.

The notes fixtures interrupt a managed edit after dispatch, reconcile its
single committed receipt and follow the original text across a dream merge
and layout change. Provider captures establish owner-only notice behavior.
The credential-free CLI and shared PTY and ConPTY tests exercise distinct edit
and forget receipts and draft preservation.

Stored message fixtures traverse a single private stream in both directions.
They advance live memory and promote a lower sequence between pages, swap
layout locations, inspect a signed legacy row and compare the same captured
message with an offline remapped restore. Attached and read-only clients
exercise scope checks. Escaped records test the serialized byte limit.
Scripted requests check that inspecting a forgotten message cannot return it
to a part's context.

Observed local results are recorded in the archived change ledgers. Hosted CI
and release results are recorded separately; the dated release evidence below
retains its stated version and platform scope.

## Native CI and release candidates (2026-09-15)

Hosted CI runs separate quality jobs for format, Rust lint, typechecking,
repository/workflow tooling, Cospec validation, managed files, documentation,
and RustSec advisories. The final CI gate requires both quality and every native
verification category to succeed. Local reproduction and task ownership are
documented in [development](development.md).

Ubuntu x86-64, macOS arm64 and Windows x64 run the whole workspace suite
instrumented in eight per-test partitions each. macOS runs at most four
at once. An Ubuntu job merges each OS's results. A merge requires every partition
job to have succeeded, takes each partition's latest uploaded attempt, requires
identical source, toolchain, profile and inventory identity with per-executable
test lists that are disjoint and complete, and then enforces the 95% workspace
line-coverage gate for that OS. A partition's test executables stop at a
deadline inside its job limit, so a stalled one fails the partition with a
diagnostics artifact instead of a cancellation. Windows on Arm runs the same
eight partitions uninstrumented as behavioral evidence: its merge checks the same
agreement but reports no coverage and enforces no threshold. On Ubuntu, macOS
and both Windows targets, the partitions include the suite's real-terminal (PTY
on Unix, ConPTY on Windows), process-cleanup and self-update tests. Linux arm64
builds and packages its executable, verifies the packaged offline runtime and accepts
it through native Homebrew, and runs the real-memory suite in three
uninstrumented partitions with an agreement-only merge and no coverage gate.
A separate Windows job verifies platform primitives, with a 95% coverage gate of
its own on x64 and uninstrumented behavior on Windows on Arm. On Ubuntu x86-64,
macOS arm64, Windows x64 and Windows on Arm, an installation job verifies offline
source installation and installed runtime behavior, then has the previous
published release's own updater install the tree's release build; on Windows it
also checks offline build-input failures and shipping DLLs, and on Ubuntu and
macOS it also accepts the installed executable through native Homebrew.
The required gate also includes Clippy for the Windows target on Ubuntu, which
checks `cfg(windows)` code without linking it; a job that prepares each pinned
upstream engine archive once for the partitions, the Windows-target lint, the
Linux arm64 memory partitions and the scaling gate to import offline; an Ubuntu
[open-time gate](development.md#open-time-gate) on the installed release binary,
which has no macOS or Windows counterpart; and an Ubuntu
[usage-scan scaling gate](development.md#usage-scan-scaling-check).

The release workflow requires the successful main push CI run and its
`ci-gate` on the dispatch commit. It also refreshes and scans RustSec before
planning. It runs the full quality jobs on the selected version commit and
builds an archive for each of its five targets, each verifying its packaged
offline runtime. The macOS executable is signed with
Developer ID and notarized, and must receive an Accepted result and a verified
Team ID signature before it is packaged. Each Windows executable is
Authenticode-signed in a separate job that verifies the configured publisher
subject before packaging; Linux archives are unsigned. A rerun revalidates and
reuses a target's package retained by an earlier attempt of the same run. The
assembled candidate is accepted natively on every target. macOS arm64 and both
Windows targets first verify the staged executable's publisher signature. Native
Windows installs the exact staged ZIP through the pinned mise backend with
isolated loopback release metadata, verifies its bundled engine, exercises an
offline conversation and durable reopen, and has the previous release's updater
install it. Linux x86-64, Linux arm64 and macOS arm64 verify their staged archive
checksums, run the extracted executable's packaged offline runtime check, accept
a native Homebrew install and previous-release upgrade of the staged bytes, and
have the previous release's updater install it; they do not yet exercise the mise
route. This proves staged installation and runtime behavior; it is not a test of
downloading the release from public GitHub.
Documentation builds in parallel with staged acceptance. Documentation deployment
must succeed before publication. After publication, the Homebrew tap is updated
from the immutable public release, and a separate Windows job per target checks
the exact public download through ordinary mise installation and a cold offline
conversation/reopen, retaining its receipt as an Actions artifact. No job
verifies a Linux or macOS public download. A failed Windows download check is
visible without mutating the release; retry that job on the same release run. See
[release operations](release.md) for the complete ordering and recovery contract,
[native signing setup](release.md#native-signing-setup) and
[Homebrew tap setup and recovery](release.md#homebrew-tap-setup-and-recovery).

The following evidence applies to v0.3.2 at
`5b952cf08f04ea115082b4200b38478dfbc115c5`:

- [Merged-main CI](https://github.com/replygirl/kuru/actions/runs/34946268806)
  passed all quality and native gates, including Windows shard aggregation.
- [Release](https://github.com/replygirl/kuru/actions/runs/34948958911) passed
  all five package builds, staged Windows acceptance, documentation deployment,
  and final publication. The whole workflow completed successfully.

This v0.3.2 record and the older records below predate native signing and keep
their original verification scope: they establish neither macOS notarization nor
Windows Authenticode. The
[v0.12.0 Release run](https://github.com/replygirl/kuru/actions/runs/47936990117)
is the observed evidence for the current signing, staged publisher-signature and
Homebrew path.

## Opt-in ChatGPT logout check

Run this manually in a private terminal with a browser available on the same
machine. Keep the sign-in link and callback private.

```sh
mise run //packages/kuru-connectors:test -- --lib auth::tests::logout::native_logout_live -- --exact --ignored --nocapture
```

Follow the link to create a disposable Kuru session. The check uses a temporary
data directory, confirms a working refresh, signs out and tries that rotated
token once more. It requires an acknowledgement, local sign-out and issuer
rejection of the refresh. It sends no inference request and never uses your
ordinary Kuru login. Record only the result, separately from loopback evidence.

## Native OpenAI authentication (2026-09-11)

Kuru completed a user-participating browser OAuth login, discovered eight
account-visible models and their effort settings, and completed a direct
GPT-6 Astra conversation using the resulting Kuru session. No development tool
inspected or copied credential files. The initial live request exposed a missing
Content-Type header; the parser now validates the bounded event stream when that
header is absent, while rejecting malformed, incomplete and falsely typed bodies.
CLI failures retain the provider's existing error instead of only the aggregate
peer failure. This is functional authentication and transport verification.

The connector suite passes 56 tests, including real HTTP browser/device flows,
concurrent refresh, private publication, logout fencing, actor tool continuation
and missing-header regressions. Installed and updated macOS executables complete
API-key model and conversation requests with an empty PATH, preserve bundled
offline memory, and expose an HTTP 403 without echoing a credential supplied by
the rejecting fixture. The complete local pre-push graph at db33c17 passed
405 tests and 96.752% workspace coverage, along with all seven static checks.

[CI at db33c17](https://github.com/replygirl/kuru/actions/runs/34621868783)
passed every static category and all five native application targets. Windows
passed 444 tests with 94.235% workspace coverage; its separate platform suite
passed 60 tests with 91.378% coverage, including actual browser error propagation
and COM cleanup. Source installation, missing/corrupt offline build-input controls,
installed offline conversations and self-update, and shipping Kuru/Dolt DLL
inspection passed. Ubuntu and macOS ARM workspace coverage exceeded 96%.

The final Windows run passed the original unobserved shell request and both
real-file lock controls: a retained lock must time out, and owned descendant
cleanup must permit actual reacquisition within a bounded observation. Original
process ownership, output and cleanup assertions remain intact. The OpenAI,
updater, plain shell and lock-observation changes are archived with their actual
native evidence. Historical observer-wrapped results and skipped steps from
failed runs are not counted as acceptance of the final implementation.

## Native delivery and public documentation (2026-09-09)

The complete package-owned mise gate passes **209 Rust tests** and **97.51%
line coverage** (8554/8772), including the CLI and native delivery tooling.
That run used the then-current 90% threshold; the current minimum is 95%.
Rust replaces every Python installer,
validator and PTY/protocol fixture; Node/npm stays local to the VitePress app.
The source installer built and executed kuru 0.1.0 from an isolated destination,
and the installed demo provider completed an offline conversation.
The actual optimized macOS arm64 executable also completed a release roundtrip:
native packaging, checksum-verified installation into a temporary directory and
native self-update, followed by a successful version check.

Hosted Ubuntu found a copied-executable launch failure before the updater ran,
consistent with the Rust/Linux concurrent spawn and writable-descriptor race.
Updater fixtures now prepare independent executables in a dedicated Rust child
and wait for its exit before launch; no retry or timing delay masks the failure.
The preserved-version assertion follows the crate version so release verification
continues to work after a version bump.

The pre-push gate also exposed concurrent SQLite initialization contention.
A controlled WAL-transition regression failed immediately against the original
implementation and passes with a five-second retry limited to SQLITE_BUSY at
that transition. Deadline and non-busy errors, four independent initializing
processes, the existing eight-thread startup and corruption checks all pass.
The process fixture also exercises libtest's single-thread output format and
bounds startup readiness with captured diagnostics and child cleanup.

The release suite uses actual Cocogitto and Communiqué binaries with disposable
Git histories and local HTTP fixtures. It verifies scoped version stamping,
signed-commit payloads, immutable tags, incomplete-draft recovery, checksum
rejections, factual fixture notes and preserved reviewed output. No live release
or tag was created. The release app's actual permissions and scoped repository
access were verified; it bypasses only the PR/check ruleset.

Standalone cospec's duplicated embedded entrypoint required a narrowly scoped
compatibility preload. Tests verify a single JSON response and preserved clear,
hard, soft and missing-artifact gates, including a checkout path with spaces.
No external Bun or OpenSpec installation is required.

The docs production build passes native link, anchor, sitemap and public-content
checks. Chrome verification at 1440px and 390px covers light/dark, four framework
portraits, keyboard activation, motion preferences, local search, deep reloads
and mobile navigation. Seven screenshots were inspected; no overflow, clipping,
page errors or missing resources remained. [Hosted CI run 34393197392](https://github.com/replygirl/kuru/actions/runs/34393197392)
passed on macOS 14 and Ubuntu 24.04, including the full gate, source installation,
coverage/docs artifacts and ci-gate. Detailed evidence remains in the archived
change ledgers. Pages publication belongs to the final jobs of an authorized
Release run. The mistaken standalone dispatch (34397071952) was canceled with
zero deployments; it is not evidence of a live site.

## Hosted CI repair and portable repository layout

The first hosted main run failed in the Linux terminal fixture at shutdown.
A controlled one-second scheduling pause plus terminal resize reproduced the
same timeout locally. Fixtures now observe the current rendered draft and idle
state between commands and continuously drain terminal output through exit.
A separate real-child regression checks delayed output larger than the PTY
buffer (1 MiB) and bounded diagnostics for a stalled process.

The integrated repair passes `mise run check`: **148 Rust tests**, **11 installer
tests**, two Python PTY-driver regressions and **97.64% coverage** (6731/6894),
with all formatting, lint, strict-spec and managed-drift checks. The three PTY
flows retain chat, selectors, cancellation, persistence and terminal restoration.

The app now lives at `apps/kuru-tui`; all runtime source is unchanged. A direct
Cargo install from that path succeeded and the installed executable reports
`kuru 0.1.0`. `AGENTS.md` is canonical; `CLAUDE.md` imports it. Cospec generates
Claude Code, Codex and OpenCode integrations, with repeatable generation and no
drift. Hosted results remain tracked by the PR and main runs in GitHub Actions.

## Private GitHub repository preparation

The initial hosting preparation for [replygirl/kuru](https://github.com/replygirl/kuru)
passed `mise run check`: **147 Rust tests**, **11 installer tests**, and
**97.64% coverage** (6731/6894), plus lint, format, workflow and cospec checks.
Conventional PR-title positive/negative probes passed. A review of all 192 existing
historical blobs found no credential-shaped content; no local state or credential
artifacts were tracked. This is a scoped publication review, not a security audit.

The repository was created privately, with squash-only merging, automatic merged
branch deletion, issues enabled and unused wiki/projects disabled, matching the
cospec reference. Source includes a stable `ci-gate`, PR-title validation,
contributor/security guidance and authenticated private clone instructions.
Hosted results are available in [GitHub Actions](https://github.com/replygirl/kuru/actions).
No release tags or visibility change are part of initial repository creation.

## Quiet ambient correction

The follow-up motion correction passed `mise run check` on 2026-09-09:
**147 Rust tests**, **11 installer tests**, **97.64% workspace line coverage**
(6731/6894), and all lint, format, tooling and cospec checks.

Two new regressions failed against the prior implementation: typing changed
portrait/composer cells, and ambient time changed contour characters. Both now
pass across all four frameworks. Typing, paste and editing leave decoration
alone; timed frames retain every glyph and position, with RGB channels changing
by at most two levels per 250ms sample. The ambient cycle lasts 24 seconds.
Existing mode selector, persistence, busy indicators, focus and static-motion
checks pass. The earlier typing-ripple behavior described below is superseded.

Actual terminal-cell exports were generated and the quiet Freudian contour was
visually inspected. The existing cmux preview was refreshed with the same state
store. The full gate also exposed a PTY fixture waiting for a provider while it
stopped draining terminal output; the fixture now drains the PTY during that wait,
preventing startup backpressure from causing a false cancellation-test timeout.

## Living interface and persistent choices

The second 2026-09-09 interface pass passed `mise run check`: **145 Rust tests**,
**11 installer tests**, and **97.63% workspace line coverage** (6797/6962).
The explicit frame-cost profile is separate from those 145 tests and passed too.
Clippy with warnings denied, formatting, tooling invariants, strict cospec
validation and managed-file drift checks all passed. No dependencies changed.

- Four actual PTY launches verify slash-command and F2/F3/F4 choices, fresh-process
  restoration, cleared effort and a real SQLite rejection of the transaction's
  final write. Additional tests cover provider pairs, invocation precedence,
  canonical path/symlink scope, project isolation and session resumption.
- The terminal smoke test observes ambient output after the old four-second
  cutoff, no idle animation under the startup override, focus pause/resume,
  navigation, paste, resize, chat and restored terminal attributes.
- A delayed local HTTP provider and real terminal verify cancellation, busy
  settings feedback, preserved drafts, rejection of late responses and successful
  subsequent work. It reconstructs terminal cells for assertions because diffs
  omit unchanged letters and spaces.
- Nine visual integration tests and four scene tests check distinct portraits,
  truthful peer routes/relationships, fixed labels and caret during animation,
  compact controls, long future model/effort strings, selectors, Unicode editing,
  narrow bounds, styled replies and error states. Actual colored Ratatui cell
  exports were inspected for all four frameworks and interaction states.
- At 140×50, 200-frame unoptimized profiles measured **1.212 ms/frame** for the
  welcome, **2.256 ms/frame** for a 500-entry conversation and **2.726 ms/frame**
  with its mode picker open. These are local render measurements, not provider
  latency or cross-platform performance guarantees. Ambient scheduling is capped
  at 4 FPS; editing and active work at 12.5 FPS.
- The final OpenAI-backed build was relaunched in the existing cmux
  `Kuru · new design` surface using the same project and preview data store.
  Temporary visual-review browser tabs were closed. External provider completion
  behavior was unchanged in this pass; the live inference checks below remain
  the earlier baseline.

Review artifacts: `KURU_VISUAL_ARTIFACTS=/tmp/kuru-visual mise exec -- cargo test
-p kuru --test visual --locked`. The explicit profile command is documented in
[terminal design](interface.md).

## First visual update

The 2026-09-09 design update passed `mise run check` with **127 Rust tests**,
**11 installer tests** and **97.62% workspace line coverage** (5997/6143), including
Clippy, formatting, tooling checks and strict cospec validation. No dependencies
changed. Seven visual integration tests exercise all frameworks, real peer events,
relationship membership, route animation, reduced motion, Markdown, long selectors,
compact status and Unicode input. The real PTY test checks RGB output, F6, both
motion startup modes, normal chat and terminal restoration.

Actual Ratatui cell exports were visually inspected, and the OpenAI-backed build
was opened in the cmux `Kuru · new design` tab with isolated preview state.
`KURU_VISUAL_ARTIFACTS=/tmp/kuru-visual mise exec -- cargo test -p kuru --test visual`
regenerates HTML/text review artifacts from the actual renderer.

## Initial harness baseline

Validated locally on macOS arm64 on 2026-09-09 with the versions recorded in
[the dependency audit](dependencies.md).

- `mise run check` passed: **115 Rust behavioral tests**, **11 installer tests**,
  Clippy with warnings denied, Rust/TOML/Python formatting, ShellCheck, Ruff,
  Actionlint, repository invariants and cospec validation/drift checks.
- Whole-workspace LLVM line coverage: **97.66%** (4999/5119). No application
  modules are excluded. A separate cross-check omitting trailing `cfg(test)`
  modules and the test-support file measured **97.25%** (3469/3567) for production
  code. That baseline enforced a 90% LLVM threshold; the current minimum is 95%.
- Real subprocess/HTTP fixtures cover Codex JSON-RPC, Responses native function
  replay, MCP stdio/Streamable HTTP, and A2A 1.0. These are deterministic protocol
  tests, not a claim that every external server/provider has been exercised.
- Native Codex 0.153.4 discovered eight account-visible models and current effort
  strings. A live GPT-6 Astra request completed under the restricted inference
  permission profile. A second live test ran the whole Freudian peer pool,
  executed Kuru's `file_read`, and returned the exact random file marker.
- Real PTY tests exercised chat, selectors, commands, resize, paste and clean
  terminal restoration. Actor cancellation tests verify provider-future teardown
  and permit recovery. The normal OpenAI app was also launched in a cmux pane.
- Source installation through mise and direct Cargo installation both succeeded
  in temporary prefixes. Installed binaries ran all four frameworks and resumed
  sessions. Release packaging, checksum installation and CLI self-update were
  exercised; corruption was rejected while retaining the prior executable.

Fresh interactive browser login was not repeated; live checks used the existing
supported Codex login. Login/device-login/status/logout command routing is tested
with a subprocess fixture. At the initial local baseline, hosted CI and release publication had not run;
the workflows were statically validated. Current hosted checks are linked above.

The [protocol documentation](protocols.md) lists the supported MCP/A2A subset.
Jungian collective memory is project-scoped. Framework profiles are computational
interpretations; these checks establish software behavior, not psychological or
clinical validity.
