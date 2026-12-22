# Spec Delta

## ADDED Requirements

### Requirement: Native ChatGPT logout reports remote and local outcomes

Kuru SHALL serialize sign-out with credential publication and attempt exactly one revocation of the latest stored refresh token with the fixed ChatGPT client at the fixed issuer before clearing local credentials. It MUST disable redirects and retries, bound receipt processing and keep all secret and remote text out of results and diagnostics. An absent grant SHALL make no HTTP request. Local sign-out SHALL retain its revision fence for every remote outcome, including cancellation. The command MUST distinguish local failure from provider refusal or uncertainty and MUST NOT affect API keys, MCP credentials or other applications' stores.

#### Scenario: Rotation settles first
- **WHEN** logout arrives during a successful refresh
- **THEN** the connector sends the rotated refresh token once, publishes the local sign-out revision under the same lease, and reports a complete successful response as an acknowledgement only.

#### Scenario: Unconfirmed revocation
- **WHEN** the issuer refuses, the reply cannot be completed, the attempt is cancelled or rotation was left pending
- **THEN** local sign-out still completes and the result distinguishes a definite refusal from an unknown outcome, without claiming invalidation or replaying the request.

#### Scenario: No local grant
- **WHEN** logout runs with no stored session, including during a first login
- **THEN** the command reports there was nothing to revoke, sends nothing and invalidates the pending login.

#### Scenario: Local failure
- **WHEN** the connector cannot establish local sign-out
- **THEN** the command reports failure without claiming the local grant is gone or exposing its contents.
