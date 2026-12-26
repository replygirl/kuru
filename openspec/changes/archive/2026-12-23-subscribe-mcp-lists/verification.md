# Verification

## 1. Subscription transport [critical]

- [x] 1.1 @integration (agent) run native stdio fixtures with negotiated subsets, wrong IDs, idle and in-call events and cancellation -> Native macOS stdio fixtures accepted only the requested and acknowledged subset for that ID, relisted a changed offer, ignored out-of-order and unrelated events, distinguished an in-flight reply from a listener closure and recorded the targeted cancellation. A lost idle pipe withdrew its stale tool selector.
- [x] 1.2 @integration (agent) observe local HTTP stream registration, list changes, a dropped stream, graceful completion, refusal and teardown -> The local HTTP test observed two paced POSTs on the same origin with matching identity and static authorization, fresh IDs and no session or cursor. A matching completion and an unsupported endpoint both stopped the task. All eight subscription and listening checks passed.

## 2. Refresh and verification [critical]

- [x] 2.1 @eval (agent) advance a controlled clock across independent listing pages and inspect a real runtime offer before and after an interleaved notice -> On macOS the controlled clock expired the earlier page without an idle request or sibling relist. Immediate and negative hints prompted one alias refresh per offer. All three targeted runtime tests passed with the local loopback listener and real managed memory. In both protocol families two old calls kept their original receipts before the provider saw the refreshed tool. Notice metadata stayed private.
- [x] 2.2 @integration (agent) run targeted legacy and modern tests, static and documentation checks and verify the public protocol guide -> All 210 targeted connector tests passed on macOS, including HTTP listener teardown on a quiet response, stale stdio routes after both normal close and pipe loss, legacy handshakes, cancellation, progress, and call ownership. Connector and runtime host and Windows-target Clippy, typechecks, formatting, docs build, links and content checks passed. Native Linux and Windows execution and coverage are left to CI. No live server or account was used.
