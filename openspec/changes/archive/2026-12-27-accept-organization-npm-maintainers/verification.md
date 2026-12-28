# Verification

## 1. Organization package registration [critical]

- [x] 1.1 @regression (agent) Run the public metadata reader and inspection on the live registration before and after the fix -> the old check threw `Confirm replygirl owns @replygirl/kuru`. The same anonymous reader and corrected inspection accepted both registered versions for a prospective 0.13.0 release. Neither probe issued a write.
- [x] 1.2 @integration (agent) Run the pinned npm publisher suite with individual maintainer logins and wrong package identities -> `mise run //packages/kuru-delivery:test:npm:publish` failed on the organization fixture before the change. All seven tests passed afterward, including rejection of wrong names, newer versions and conflicting bytes and recovery from lost responses.

## 2. Operator and installer behavior

- [x] 2.1 @integration (agent) Check a fresh npm installation against the loopback registry for every target -> `mise run //packages/kuru-delivery:test:npm` passed. The fixture observed exactly the launcher and the requested platform archive for each of the five OS and CPU pairs and the host global install, then launched offline on macOS Arm64.
- [x] 2.2 @integration (agent) Build and check the operator guide -> `mise run docs:check` passed the public build, links and anchors. `mise run lint:tooling` passed repository and workflow checks. This change does not claim a live trusted publication.
