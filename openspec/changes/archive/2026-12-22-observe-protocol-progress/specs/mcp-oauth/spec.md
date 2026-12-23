# Spec Delta

## ADDED Requirements

### Requirement: Authorization timing follows observable grant state

MCP browser login SHALL detect a missing callback and stalled loopback I/O. Each request fragment MUST renew only the I/O allowance. State, issuer and code MUST validate within the original authorization lifetime. Device login MUST honor representable server expiry from receipt, wait at least the required interval between polls and apply each `slow_down` increase. It MUST stop on cancellation, denial or expiry without issuing another poll.

#### Scenario: A fragmented callback arrives near the idle limit

- **WHEN** a bounded callback keeps progressing and validates before state expiry
- **THEN** Kuru accepts it once, while invalid peers cannot renew the original wait for authorization

#### Scenario: A partial callback outlasts authorization

- **WHEN** a peer connects before expiry but the state and code arrive too late
- **THEN** Kuru expires the attempt without exchanging a token

#### Scenario: The issuer slows polling beyond one minute

- **WHEN** a pending device grant has a long polling interval and receives `slow_down`
- **THEN** Kuru respects the increased interval up to issuer expiry and accepts a valid subsequent grant

#### Scenario: The user returns after expiry

- **WHEN** presentation or an earlier poll consumed the remaining grant lifetime
- **THEN** Kuru refuses a new token poll for that device code
