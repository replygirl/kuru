# native-secret-storage Delta

## ADDED Requirements

### Requirement: Isolated subscription credentials

Kuru SHALL bind each subscription credential to an opaque account in a fixed ChatGPT service distinct from MCP, memory and other programs. It SHALL use generation-checked records for credentials spanning native items. It MUST distinguish an absent facility from a locked, denied or temporarily unavailable one and refuse access without fetching foreign entries or prompting to unlock a desktop.

#### Scenario: Interrupted replacement
- **WHEN** a writer stops while installing or retiring any part of a subscription sign-in
- **THEN** the next locked operation recovers exactly one complete generation or a checked absence without combining generations or reading another identity

#### Scenario: Read-only status
- **WHEN** an inspector encounters a publication in progress or the native manifest changes while the sign-in is being read
- **THEN** it withholds that credential and neither mutates storage nor returns a stale bearer

#### Scenario: Existing MCP credentials
- **WHEN** an earlier MCP credential is opened beside a subscription entry
- **THEN** its original service, identity, limits, generation protocol and no-file fallback rule still apply
