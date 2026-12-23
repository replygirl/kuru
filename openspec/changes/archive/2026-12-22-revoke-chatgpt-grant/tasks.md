# Tasks

## 1. Native sign-out

- [x] 1.1 Revoke the latest stored refresh token and retain local sign-out under the lease. Exercise rotation ordering, interrupted refresh, reply loss, failure, cancellation, repeat logout and secret exclusion with connector fixtures.
- [x] 1.2 Report the two outcomes from the CLI, wire interrupt handling and check the binary under malformed workspace configuration.
- [x] 1.3 Provide an ignored live acceptance test with a fresh grant and a post-logout refresh check. Verify that ordinary connector tests skip the live case.

## 2. Documentation and acceptance

- [x] 2.1 Update the command and authentication references with remote outcomes and limitations. Verify the built site with `mise run docs:check`.
- [x] 2.2 Record cross-surface acceptance and the status of the separate live check in the verification ledger. Validate the completed change strictly.
