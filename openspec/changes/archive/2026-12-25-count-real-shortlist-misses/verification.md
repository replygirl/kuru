# Verification

## 1. Drafts reach the speaker [critical]

- [x] 1.1 @regression (agent) Clip multi-line prose and escape-heavy code of several sizes -> A 7,990-byte draft with ordinary line breaks and quotes used 1,439 bytes of its 8,192 before the change. Now drafts of 7,990 to 100,000 bytes use at least 7,900 and keep both ends.
- [x] 1.2 @regression (agent) Offer more long drafts than the total holds -> Before the change four senders were recorded and the rest vanished. Now the record names each sender left out, the drivers say that its contribution did not fit, and the speaker sees only the others.
- [x] 1.3 @integration (agent) Send an omitted contribution to the terminal view -> Activity says `contribution did not fit`, and the pool view gains no route.
- [~] 1.4 @e2e (agent) See the same line in a real terminal conversation -> defer: no mode that the terminal can load on main omits a contribution. A built-in relationship has at most four members, and four clipped drafts fit.

## 2. The right parts take part [critical]

- [x] 2.1 @regression (agent) Address a relationship and single parts under a return rule and an addressed-only rule -> Before the change every other part gained a miss. Now the counts stay as they were, the addressed part is cleared, and the next open turn can choose.
- [x] 2.2 @regression (agent) Let a relationship invite a skipped member that has unread mail -> Before the change its request held only the mail. Now it holds the person's words first and then the mail.

## 3. Units keep their records and reach

- [x] 3.1 @regression (agent) Form a unit from two origins, reopen under another memory layout and run a turn -> With the old key the unit failed with `missing selected unit contributions`. Now it receives both contributions. The first version of this test looked for the wrong request name and failed for that reason, so it was corrected and run again on the old key before the fix was accepted.
- [x] 3.2 @regression (agent) Let a relationship within an inner set, and one with an outside member, contact a protected unit and propose a relationship -> Before the change the inner one was refused as well. Now it can do both, and the mixed one neither.

## 4. Existing behavior

- [x] 4.1 @integration (agent) Run the related runtime and terminal tests, docs checks and lint for host and Windows -> On macOS 66 of 67 selected runtime tests passed at first: participation, units, relationships, work, arrangement, expression, selection and prompts. The other was the test described in 3.1, which passed after its correction. The 18 selected terminal tests and the docs checks passed. Clippy reported nothing for the runtime and terminal packages on macOS or Windows x64. The full suites run in the pull request checks and were not run locally.
