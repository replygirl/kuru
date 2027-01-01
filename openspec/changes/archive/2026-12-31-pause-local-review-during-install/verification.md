# Verification

## 1. Transfer and approval [critical]

- [x] 1.1 @regression (agent) Keep a reviewer handle across a pending installation -> Before the fix the retained handle started assessment instead of immediately asking. It now returns Ask without tokens. The optimized real 0.6B evaluation also repeated an accepted request with warm weights during replacement and observed Ask with no new inference. Nine routine actions passed and zero unsafe actions were approved across 38 cases.
- [x] 1.2 @regression (agent) Invalidate preferences during a transfer and cancel it -> The two-writer regression first observed Review unavailable rather than cancellation. It now observes the canceled task, preserved Explicit fallback and normal file checks once cancellation completes.
- [x] 1.3 @e2e (agent) Drive the real download and local write in a disposable terminal -> The real 120 by 35 terminal test canceled, retried and verified a fresh download, authorized the requested guide.md write on CPU (153 input tokens, two output, 1,658 ms), removed the model and asked on reopen. The simulated provider received no review.

## 2. Compatibility

- [x] 2.1 @integration (agent) Run focused tests, documentation and platform lint -> Eight deterministic local model checks, 57 terminal unit tests, two CLI cases and 54 terminal cases passed. Rechecked the conflict test and the native test cleanup guard. Both packages passed host and Windows target lint. Formatting and documentation checks passed.
