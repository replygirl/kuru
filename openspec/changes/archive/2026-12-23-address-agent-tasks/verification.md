# Verification

## 1. Task contract [critical]

- [x] 1.1 @runtime (agent) send the same ID in separate conversations and inspect root, part and non-ingress records -> Real isolated Kuru processes returned distinct task IDs and transcript answers for the same message ID in two conversations before and after restart. Root access to a part task returned -32001. The runtime fixture hid a lookalike local session and its private sentinel from the list.
- [x] 1.2 @runtime (agent) list equal-timestamp work using status, context, timestamp, history and cursor options -> The isolated-store list test passed with equal timestamps, one item per page, stable identity ordering, matched totals, empty final token, history limits, artifact omission and invalid filter or cursor rejection. The packet test omitted duplicate history first and explicitly marked an oversized answer.
- [x] 1.3 @integration (agent) read and cancel an admitted provider call while its guard remains held and retry after settlement -> The live-provider runtime test obtained the running task despite a held turn guard, cancelled it once, reported the uncertain dispatch, rejected repeat cancellation and then ran fresh work. A separate unfinished journal stayed failed through retries without another provider call.

## 2. Delivery [critical]

- [x] 2.1 @e2e (agent) start isolated Kuru, finish or interrupt work, stop and reopen the project -> On macOS both native restart fixtures passed. A detached turn drained on hangup, a second interrupt cancelled another, and reopening each isolated project preserved the correct terminal task and transcript.
- [x] 2.2 @regression (agent) check docs, formatting, host and Windows-target static checks, locked builds and strict specs -> After correcting a legacy test that used GetTask as an unknown method, 33 filtered runtime tests and all 13 native server tests passed on macOS with the isolated prepared supervisor. Locked app and runtime typechecks and host and Windows-target Clippy passed. Cargo formatting, docs build, links and content passed. Only the already-locked time 0.3.55 became a direct dependency. Native Windows, Linux and coverage remain CI checks. No live account or external service was used.
