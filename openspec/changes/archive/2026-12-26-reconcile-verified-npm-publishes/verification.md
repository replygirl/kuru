# Verification

## 1. Native input and publication safety [critical]

- [x] 1.1 @regression (agent) Parse the actual native npm task and check fresh-host prerequisites -> the task declares both speech and engine preparation before either platform command
- [x] 1.2 @regression (agent) Return old package metadata immediately after an acknowledged publish -> bounded reads see the expected integrity without a second write
- [x] 1.3 @integration (agent) Publish fixture packages to a disposable loopback listener with the pinned client -> delayed, lost and interrupted replies preserve order and prior versions and never expose the launcher early
- [x] 1.4 @regression (agent) Inject a persistent missing version, a conflicting digest and a newer version -> missing evidence exhausts only the bounded read allowance, while conflicts and downgrades stop immediately
- [x] 1.5 @regression (agent) Return authentication, transient and stalled outcomes with synthetic secrets -> the reported cause and status identify the safe next step, no private text escapes, progressing stages may outlast one silence interval

## 2. Delivery integration

- [x] 2.1 @integration (agent) Exercise workflow contracts, delivery lint, type checking, documentation and managed files -> scoped checks pass without a release dispatch or live credentials

## Evidence

On macOS arm64, the new delivery test initially failed because `//packages/kuru-connectors:speech:prepare` was missing. After the task change, `mise tasks deps //packages/kuru-delivery:test:npm:native` showed both speech and engine preparation. `mise exec -- cargo test -p kuru-delivery --locked --all-features --test npm -- --test-threads=1` passed all six active cases. Of the two separate client entries, `mise run //packages/kuru-delivery:test:npm` passed the pinned npm offline launcher check. The optional pnpm client was outside this change.

Four new or extended loopback cases failed before the publisher fix. Changing the query alone still left the first acknowledged carrier unconfirmed on the first stale read. The old whole-process timeout also lost the actual client failure when two active stages together exceeded it.

`mise run //packages/kuru-delivery:test:npm:publish` passed all six final cases with the package-pinned client, synthetic identity values and a disposable loopback listener. The registry returned stale metadata twice per successful write and lost one response. An interruption after two writes preserved the prior launcher. Recovery completed all six versions in order, then skipped them on a second pass. Newer versions, divergent bytes, a missing previously confirmed carrier and persistently missing evidence all prevented further publication. The delay callback recorded the four bounded waits without sleeping on metadata retries.

The client distinguished startup failure, inactivity termination, E503 and E403. The two delayed HTTP stages completed across more than one scaled idle interval. Neither the assertions nor a scan of final fixture output exposed the synthetic request, bearer, identity or private response markers. A malformed registry body stayed out of the diagnostic.

The staged Windows runners, public npm registry, real GitHub publisher and release jobs were not exercised locally. They require native CI and an authorized release. No public registry writes, live issuer requests or user credential access occurred.

Delivery Clippy passed for both the host and x86_64-pc-windows-msvc with all targets and features, locked dependencies and warnings denied. Delivery type checking passed on the host. `mise run lint:tooling ::: format:code ::: docs:check ::: cospec:managed:check` passed, including the public documentation build, content and local links.
