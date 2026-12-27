# Verification

## 1. PR test selection

- [x] 1.1 @integration (agent) Run the isolated PR filter fixture on macOS -> Before the change only pivot reached the runner. Afterward imported and pivot passed through. Local definitions, other modules, qualified calls, receivers and duplicate module names did not widen the trace. Empty selection still ran the whole owner.
- [x] 1.2 @integration (agent) Replay 5fdf553dc to 21554d706 through pr-impact.sh and pr-tests.sh --count -> 11 filters grew to 23 with the 12 gateway session callers including the disclosure case. Four control diffs had byte-identical selections. Five paired package runs took a median 1.90 seconds before and 1.94 seconds after.
- [~] 1.3 @runtime (agent) Observe an affected GitHub Actions PR test job and its required gate -> defer: The change is local and has no hosted run yet.
