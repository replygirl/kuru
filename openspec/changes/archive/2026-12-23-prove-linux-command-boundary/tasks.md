## 1. Isolate Linux fixture launch

- [x] 1.1 Pin Linux-only test dependencies and verify the package type-checks for both supported Linux targets.
- [x] 1.2 Add a private fixture setup role and kernel restrictions. Prove readiness and refusal ordering with an invalid setup that cannot leave the command's marker.
- [x] 1.3 Bind file requests to held roots and protected paths. Exercise writes, deletion, renaming, symlinks, hard links and descendants in the Linux fixtures.
- [x] 1.4 Apply independent network and process restrictions. Exercise route selection, real local listeners, group changes and owned cancellation.

## 2. Native evidence

- [x] 2.1 Verify the bundle-build cache inventory, package checks, repository formatting and planning validation. Record native results by host and distinguish pending PR runner evidence from local release claims.
- [x] 2.2 Run the fixture's suite on a native Linux Arm64 runner in the full CI workflow, and verify the workflow contract test pins that leg.
