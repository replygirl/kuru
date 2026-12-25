# Verification

## 1. A close that races the worker's exit settles [critical]

- [x] 1.1 @regression (agent) Retire the worker's channel while two threads queue closes and a third sender stays alive, before and after the change -> On Linux arm64 the former exit, which only dropped its receiver, stranded an accepted command in 30 of 30 runs, always within the first eight rounds. The new exit released every command in 10 of 10 runs of 1,000 rounds. The committed test uses 100 rounds.
- [x] 1.2 @regression (agent) Race real `Rpc::close` calls on a confirmed session against the former exit -> The first run left close 61,264 waiting until the test's bound, with the phase already confirmed. Seven of twelve further runs of up to 200,000 closes did the same, and the rest passed. This chance-based form was replaced by 1.1.
- [x] 1.3 @integration (agent) Run the connector unit tests on Linux with the native keyring and the stdio fixture -> 402 passed, including every RPC and MCP close, hold and cleanup test. `retained_cleanup_uses_capped_exponential_observation_backoff`, a shell test with 10 to 20 ms limits, failed once on a heavily loaded host. It then passed 15 of 15 runs both with and without this change.
- [~] 1.4 @integration (agent) Reproduce the whole hang from job 159345325025 through the CLI -> defer: 4,000 `kuru tools` runs of the same server mix on the unchanged code did not hit the window. The link to that job rests on 1.1, 1.2 and the processes it left: `kuru` and one idle fixture.
