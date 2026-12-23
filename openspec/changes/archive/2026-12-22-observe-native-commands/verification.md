# Verification

## 1. Effective hook policy [critical]

- [x] 1.1 @integration (agent) load TOML through the native parser and check the public schema against defaults, explicit old values and invalid caps -> Both lifecycle_hook core integration cases passed on macOS. Native config and the published schema keep omitted totals absent, accept the former defaults explicitly and reject zero and above-max values.
- [x] 1.2 @integration (agent) change a reviewed hook between default silence and explicit limits -> lifecycle_hooks_validate_order_bounds_layers_and_manifest_authority passed. Explicit 5,000 ms and 120,000 ms values each changed the hook claim digest and retained the same count-only display.

## 2. Hook command settlement [critical]

- [x] 2.1 @unit (agent) advance a controlled clock through bounded activity, silence, overflow, explicit aggregate overlaps and worker progress -> Paused-clock command and hook tests passed. They cover pipe fragments beyond a single window, overflow without renewal, exact overrides through post-exit draining, equal-deadline launch identity, a stalled start, ongoing and retained workers, optional totals and overlapping active leases.
- [x] 2.2 @integration (agent) run real hooks through the connector including caller loss, held pipes and descendant cleanup -> macOS hook cases passed in the 59-case focused connector run. They exercised separate stdout and stderr pressure, an escaped writer, post-exit caller loss, exact root reap, owned descendant cleanup and release of the lease and tracking before result delivery.

## 3. Shell settlement [critical]

- [x] 3.1 @unit (agent) drive controlled time through command activity, idle expiry, caller totals and cleanup phases -> The controlled shell pipe wrote across 30 simulated seconds. Default inactivity admitted both fragments and the explicit total admitted only the first. The missing-handoff and owner shutdown clocks followed separate deadlines. Per-stream overflow stopped renewing either clock.
- [x] 3.2 @integration (agent) exercise real command output, timeout, cancellation, ownership retention and shutdown -> The final macOS connector run passed all 59 selected cases including real shell execution, independent bounded output, finite environment, cancellation, interruption, backoff and retained ownership. A prior rerun exposed a caller racing the native cleanup result and losing EOF evidence. Restricting the fallback to absent handoff preserved the completed stderr witness on rerun.

## 4. Cross-package consistency

- [x] 4.1 @regression (agent) check affected Rust targets with host and Windows-target lint and focused runtime tests -> Scoped core lint and host plus Windows-target connector, runtime and TUI lint passed. The 22 selected runtime tests passed on macOS. Native Linux and Windows execution and the 95% combined coverage run remain with CI to avoid duplicate suites.
- [x] 4.2 @integration (agent) build and check public docs, formatting and Cospec -> Formatting, public docs build, local links and content checks passed. Strict validation passed before implementation. The timing reference and schema distinguish omitted caps from explicit values.
- [x] 4.3 @e2e (agent) run a real PTY lifecycle-hook flow with the isolated CLI -> All three selected macOS PTY cases passed. The CLI rewrote input, annotated without exposing hook output, remained usable across refusals and prevented recursive hook launch.
- [x] 4.4 @eval (agent) exercise deterministic actor requests with real hooks and fake provider replies -> The 22-case runtime run with isolated macOS fixtures passed. A denied pre-tool call kept the original receipt without file effects, malformed hooks refused provider dispatch and cancellation reaped a pre-turn hook before return.
