# Verification

## 1. Tell the person whose request stopped [critical]

- [x] 1.1 @regression (agent) decline an assignment to a named part in the real terminal -> On macOS Arm64, asking the original binary to identify the assigned participant in the decline frame failed. The conversation displayed a UUID despite the picker and sidebar showing Reality. The same PTY passed after the correction and verified that privateWest stayed idle until explicit confirmation, even after a prior request to another route.
- [x] 1.2 @e2e (agent) cancel, decline and then approve in the subscription chain PTY with isolated loopback endpoints -> The exact subscription chain PTY passed on macOS Arm64. The held request stopped at cancellation. The synthetic studio endpoint had zero calls through the declined request and one after approval. A resumed CLI turn made the second call and a later 401 left that count unchanged. Both terminal cases passed again after temporary screen output was removed.
- [x] 1.3 @manual (agent) inspect the failed native frame and a corrected local frame at a practical terminal width -> Windows x64 job 160868901465 displayed a UUID and split the reason across the Activity sidebar. On the corrected local build the 120 by 35 frame identified Desire and studio and showed sharing declined on the same row. The 138 by 40 frame identified Reality and privateWest, matching the selected model and sidebar. Both frames showed the ready composer. The proposed file diff and the entire PR each selected both cases. Format and strict host and Windows x64 lint passed.

## 2. Native Windows

- [~] 2.1 @e2e (agent) run the original ConPTY case in Windows CI -> defer: rerun on the native Windows x64 worker after updating the PR. The macOS PTY and cross-target lint do not run ConPTY.
