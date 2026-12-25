## ADDED Requirements

### Requirement: Authenticated A2A routes

An authorized A2A call SHALL validate the configured agent's public card before sending a message. The connector MUST restrict credentials to the reviewed interface, refuse redirects and prevent reflected secrets and raw diagnostics from reaching any projected result. A failed negotiation MUST NOT be treated as an uncertain message send.

#### Scenario: Compatible configured interface

- **WHEN** a public card describes the exact reviewed endpoint with compatible A2A 1.0 JSON-RPC, text modes, capabilities and static security
- **THEN** Kuru sends the scoped headers only to the configured endpoint
- **AND** the message carries only the actor's explicit text and protocol fields

#### Scenario: Incompatible or untrusted card

- **WHEN** a peer advertises only a different URL, version, binding, content mode or unsupported security, requires a missing credential, or attempts a redirect
- **THEN** Kuru refuses the affected request without sharing text or forwarding credentials to any new destination

#### Scenario: Private errors and external content

- **WHEN** a peer rejects authentication, returns a malformed or non-text result, reflects a credential, or a local turn fails
- **THEN** Kuru exposes a safe category or an explicit omission
- **AND** neither raw peer diagnostics nor private local provider errors reach protocol callers or tool records.
