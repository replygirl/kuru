# Verification

## 1. Process lifetime [critical]

- [x] 1.1 @integration (agent) Start and poll real native commands, then terminate a tree and close its host -> On macOS the real ToolHost returned a live handle, exposed a nonzero exit and preserved that exit under a later stop. The executable child fixture connected through a loopback socket on each run. Peer takeover, local stop, close_session_jobs, presence loss and host shutdown each ended the child and released the retained native lease.
- [x] 1.2 @integration (agent) Exercise rejected starts, dropped callers, occupancy and delayed cleanup -> The current-thread test dropped a pending start before registration and no command ran. Eight reserved slots refused another start and replaced only a confirmed terminal entry. Injecting interrupted Unix cleanup exposed cleanup_unconfirmed and prevented session release until the worker settled and dropped its lease. A paused clock also proved a stop before registration retained the job through an unconfirmed handoff and accepted the eventual runner result.
- [x] 1.3 @integration (agent) Read incrementally from both streams with a split secret and lagging readers -> The macOS process split a test credential over two controlled writes, and the public and actor readers saw the safe prefix and redaction marker. Separate readers, empty repeated polls, stderr, UTF-8 split boundaries, bounded lag and skipped byte counts passed. The tight 256-byte tool projection preserved status without a separate recovery handle.

## 2. Tool and session isolation [critical]

- [x] 2.1 @integration (agent) Exercise permission evaluation, hook rewrites, tool schemas and unattended dispatch -> Core selector and configuration schema checks passed. A real pre_tool command rewrote the shell_start arguments, with a matching hook event and invocation ID. The ensuing shell denial created neither a process slot nor its filesystem marker. Direct no-approval and deny exited with status 3. The native shell catalog and 256-byte projection checks passed.
- [x] 2.2 @eval (agent) Run acting parts through a peer handoff and a withholding policy -> Managed actor turns with two work policies passed. With active peer grants a second part read only new output and stopped the command. Without them it received neither data nor control. A later shell denial withheld the initiator's read while a person could still stop it. The peer prompt excluded the initiator's private marker. Every continuation followed one charged, settled tool action.
- [x] 2.3 @runtime (agent) Run multiple managed turns, repeat a completed start and leave the session -> An exact completed-turn retry sent no further provider request and left one job. The real process remained live across later turns. New session selection invalidated both old and fresh table views and the separate native lease-loss fixture ended its child.

## 3. Local user control [critical]

- [x] 3.1 @e2e (agent) Inspect and stop a mode-restricted background command from a real terminal -> The macOS PTY used a real shell and a loopback Responses provider. Completed frames showed the live handle, local output once and stopped state during a held request. No observation dispatched work or included the output marker in any model input. Both direct refusals exited 3 with clean stdout and the expected JSON error. Sorted registration and palette navigation passed.

## 4. Compatibility

- [x] 4.1 @regression (agent) Run existing shell checks, formatting, host and Windows lint, configuration, docs, repository and CoSpec checks -> On macOS 18 foreground shell, preview and clock checks passed, alongside the native child fixtures, managed turns, real PTY and core schema checks above. Cargo formatting and Clippy with warnings denied on core, connectors, runtime and TUI passed for the host and Windows target. Documentation formatting, build, link and content checks, repository checks and strict change validation passed. Native Windows/Linux runs and combined coverage await CI. No real provider, account or external service was used. The branch uses existing shell authority, with separate confinement work to follow.

## Integration checks on 2026-12-26

The native job checks passed on macOS, including a detached child holding both pipes, a live writer in the same process group, delayed shutdown and takeover. Eight platform checks verified ownership through reaping. The related host Clippy pass was clean.
