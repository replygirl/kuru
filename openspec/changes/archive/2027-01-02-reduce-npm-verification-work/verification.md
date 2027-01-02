# Verification

## 1. Preserve publication decisions [critical]

- [x] 1.1 @equivalence (agent) run the original publisher cases before and after with the pinned npm client on loopback -> the original 13 cases passed on loopback. All 15 updated cases passed with Node 26.15.1 and npm 12.2.3. The upload sequence, ten-minute successful-client budget, short failed-client window, retry-only reads, lost-reply recovery and launcher download checks still pass. Updated request counts cover the optimization and simultaneous GETs.
- [x] 1.2 @integration (agent) exercise delayed metadata, conflicting records and concurrent public downloads -> the pinned client and loopback server verified one write on missing confirmation, all six reads after uncertain client failure, refusal of a changed or newer full inventory after a successful probe, no redirect following, and completion of all five streams before the launcher.
- [~] 1.3 @runtime (human) observe the next separately authorized Release npm job on GitHub-hosted Ubuntu -> defer: the hosted job requires an authorized public release. Loopback measures request counts and concurrency only. The public registry determines visibility times.

## 2. Keep repository checks green

- [x] 2.1 @integration (agent) run documentation checks, tooling lint and strict change validation -> docs:check, lint:tooling, cospec:managed:check and all 86 specs passed strict validation. The dependency lock diff was empty.
