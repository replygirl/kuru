# Verification

## 1. Isolated authority [critical]

- [x] 1.1 @integration (agent) Mutate Release order, identity, grants, artifact selection and action pins -> The workflow contracts reject each mutation.
- [x] 1.2 @integration (agent) Exercise public readiness and package byte validation against fixture metadata -> Missing owner setup, malformed data or changed bytes stops the operation before a write.
- [~] 1.3 @manual (human) Check actual npm owner configuration, hosted OIDC and immutable versions during an authorized Release -> defer: Requires the owner to configure the dedicated npm trusted publisher and an authorized Release on GitHub-hosted infrastructure. Local checks use only disposable loopback targets.

## 2. Immutable recovery [critical]

- [x] 2.1 @e2e (agent) Use a loopback fixture and pinned client, interrupt midway and retry -> Only absent matching versions are written, with the stable launcher last.
- [x] 2.2 @regression (agent) Change integrity, lose a reply, retry an older release and inject lifecycle scripts -> No replacement, downgrade or script execution occurs.
- [x] 2.3 @integration (agent) Run existing release, package, documentation and static checks -> Existing release and installation contracts pass.

## macOS Arm64, pinned Node and npm

- `MISE_LOCKED=1 mise run //packages/kuru-delivery:test:npm:publish` passed all four local cases. npm 12.2.0's `lib/utils/oidc.js` checks GitHub through `ci-info`, requests the audience derived from the registry hostname and uses the two Actions token-request variables. The fixture sent exactly these three GitHub variables to the real pinned client. Its loopback servers observed the requested audience, synthetic identity, exchange for the scoped package and registry bearer on all seven attempts. No local credentials, publisher administration or public writes were used.
- The disposable registry interrupted the third platform publication, accepted it on retry and dropped that reply. Recovery issued the remaining platform writes before advancing the stable launcher, then performed zero writes on another retry. Incorrect archive identity, stale retries, mismatched version integrity and synthetic package scripts were refused or left inactive. A stalled read reached its signal limit. A stalled child was stopped and the metadata was read again before reporting the unconfirmed result.
- `mise run //packages/kuru-delivery:test:release-contracts -- -- --test-threads=1` passed 74 active tests with three separate acceptance entries ignored by design. Both selected `repo_validation` checks passed for package ownership and workflow checkout scope. These checks ran again with the four loopback tests after the final timeout change.
- The delivery package's `lint`, `typecheck`, `lint:windows`, root `lint:tooling`, `format:code` and `docs:check` passed. The public docs check passed again after documenting both bounds. The preceding native installation change records the isolated local macOS terminal and offline package result. Other supported systems still require native CI. No release dispatch, hosted identity exchange or public package mutation was attempted.
