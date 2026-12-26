# Verification

## 1. Close proof survives interruption [critical]

- [x] 1.1 @regression (agent) Hold a real SQL connection, drop the first close waiter after pool admission shuts, then close a clone -> Before the fix, the second close returned Ok and the native exclusive lock was acquired while the checkout was held. The first run retained a fixture with an unreaped owner. Repeating with an explicit wait for that reaper confirmed both premature successes. After the fix, `cancelled_close_keeps_publication_until_the_held_pool_drains` observed a pending close and a busy lock.
- [x] 1.2 @regression (agent) Keep a connection through a confirmed supervisor reap and failed final drain -> Before the fix, a clone returned success after the first close reported an exhausted post-reap drain. After the fix, `post_reap_pool_drain_reports_a_connection_that_never_returns` observed an error on retry and a busy publication lock while a stale clone remained.
- [x] 1.3 @integration (agent) Release a held checkout and observe completion with real Dolt -> After releasing the checkout, the cancellation test observed the pending close complete, zero pool connections, successful exclusive publication and a successful third close. `a_closed_store_ends_its_admission_while_another_handle_remains` also passed.

## 2. Neighboring lifecycle behavior

- [x] 2.1 @integration (agent) Run focused recovery and publication checks, formatting and memory lint -> All eight selected memory library tests passed serially on macOS arm64 against the prepared Dolt supervisor. They covered both regressions, ordinary publication, an attached reader, retained clone refusal, a returned checkout after reap, owner release on rejected publication, and endpoint retirement order. Memory formatting and all-target host Clippy with all features and warnings denied passed. Scope excluded other platforms, the full suite and coverage.
