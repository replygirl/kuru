# Verification

## 1. Checked worker trees [critical]

- [x] 1.1 @integration (agent) Resolve worker and peer-only declarations with default, lower and invalid bounds -> Six core cases passed, including work defaults, accepted and refused declarations, weights at a single slot and the policy revision check. A prior run exposed an outdated destination golden. The verified work digest now covers each destination and ceiling, default depth and fan-out, and valid and rejected limits.
- [x] 1.2 @eval (agent) Run children on a single permit under an isolated mode and exhaust depth, fan-out and tool slots -> Managed nested runs with one permit stopped at the lower depth, fan-out, mixed handoff share and turn cap. The child saw only its brief. Its private answer appeared only in the direct requester's transcript. A declined child review and a missing answer each produced one typed refusal. Activating a nested instruction invalidated earlier proposals from the worker, its sibling and the initiating part.

## 2. Deterministic execution [critical]

- [x] 2.1 @runtime (agent) Script opposite sibling completion orders against a shared allowance -> The two scripted orders overlapped the same two starts and admitted only the first proposed write under the three-slot cap. Both returned ordered receipts with the same limit, five ledger attempts and 35 input tokens.
- [x] 2.2 @integration (agent) Interrupt a sibling waiting on a provider beside a live native shell -> The managed cancellation fixture interrupted a waiting sibling and a real shell in its sibling’s child. All three provider handles and both permits were released, four attempts charged 34 input tokens, the waiting sibling was cancelled, and the child and parent stayed unconfirmed with one unknown receipt. The command descendant was gone.

## 3. Visible limits and compatibility [critical]

- [x] 3.1 @e2e (agent) Exercise an isolated provider over the real headless command and review documented limits -> Two real macOS terminal and headless fixtures passed against the isolated issuer. The nested leaf never started its proposed third worker. The JSON turn reported worker-depth without private content. The existing session grant covered only the permitted file and the next prompt named the worker and its part. Updated mode, architecture, usage and hook guidance.
- [x] 3.2 @regression (agent) Run golden dispatch, journal and approval fixtures, formatting, static checks, docs and CoSpec -> On macOS, 31 runtime cases passed, including four reference modes, peers and journal recovery. The one ignored helper was invoked by the real shell test. All six core cases and both terminal cases passed. Cargo fmt, repository metadata, docs build, lint and local links passed. The macOS test build emitted a compact-unwind size warning. Strict change validation and the apply gate passed. Full Clippy is scheduled on the integrated tree due to host load. Native Linux and Windows execution and coverage remain with CI. No live account was used.
