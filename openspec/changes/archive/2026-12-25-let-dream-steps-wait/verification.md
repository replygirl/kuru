# Verification

## 1. Waiting costs other sessions nothing [critical]

- [x] 1.1 @regression (agent) Attempt a step while a real backup is held at its completed cut, with another session writing -> When the step queued for the gate, the other session's write was refused as "not started". Now the step is refused at once and all 20 writes are admitted. Cancelling the dream then settles, and 20 more writes are admitted, while the backup is still held. The backup then completes.
- [x] 1.2 @regression (agent) Let a step wait beside a running request, then close its connection -> When the step queued, the other session was refused here too. Now its writes are admitted while the step waits. The owner reports the closed connection's handler as ended while the request is still running, and later writes are admitted. A second step waits the same way and runs once the request ends.
- [x] 1.3 @unit (agent) Check the gate's rules directly -> A step waits for every running request, runs alone and wakes the next step. A backup that starts during the wait ends it. A step that settles a decision this owner was never prepared for runs beside requests.
- [x] 1.4 @integration (agent) Repeat the publication and gate tests, and run the backup, progress and protocol suites -> On macOS 23 of 23 repeats passed under load, and 98 tests passed in the wider run.

## 2. Compatibility

- [x] 2.1 @integration (agent) Run the runtime's dream and personal memory tests -> 53 passed on macOS.
- [x] 2.2 @unit (agent) Check the protocol pin and scoped lint for the host and the Windows target -> The change does not touch the pin. Clippy passed on both targets. Native Linux and Windows runs remain with CI.

## 3. Corrections after review [critical]

The review of this change found that the wait also held the publication locks. These checks ran on macOS after the change moved onto main c814172a3. They used a build in which each correction could be switched off, and the switches were then removed. Each check fails when only its own correction is off.

- [x] 3.1 @regression (agent) Hold a request in a real project owner, publish a real mixed dream, and open both stores from other sessions while it waits -> Both opens succeed and a write is admitted. Without the correction the project's open fails with "a mixed dream needs exclusive access to both stores".
- [x] 3.2 @regression (agent) Cancel that dream while the request still runs -> Publication returns the cancellation, the decision record is gone, and both stores work. Without the correction it ends only at the client's reply limit. When the closed connection is not replaced, the decision stays unsettled.
- [x] 3.3 @regression (agent) Require the owner's refusal in the backup check -> A step that is admitted, or that waits for the backup, now fails the check. It fails when a backup counts as an ordinary request.
- [x] 3.4 @integration (agent) Open a store whose decision has no live coordinator -> The two-store test still settles it, after both owners restart. The seven publication and gate tests passed.
