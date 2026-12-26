## ADDED Requirements

### Requirement: Recognize a project API recipient

A conversation SHALL check the selected API recipient before provider contact. Recognition MUST bind the canonical project and physical store to the protocol and full normalized endpoint. Kuru MUST require affirmative local review before disclosing existing project context to an unknown recipient. Retain only opaque evidence outside history. Only a verified unused project MAY establish one initial direct destination without prior approval.

#### Scenario: Reuse an existing approval
- **WHEN** a person confirms an endpoint in an existing project and later chooses another alias, credential or model at that exact destination
- **THEN** the approved destination is recognized on resume and in new sessions without another review.

#### Scenario: Separate configuration authority
- **WHEN** a trusted configuration or a command selects another endpoint, a different path or a different protocol at the same address
- **THEN** the person sees the provider name, protocol, origin and destination fingerprint without the private path, query or credentials
- **AND** declining, missing terminal input or lack of a decision cannot grant permission or trigger a catalog request for the conversation.

#### Scenario: Inspect without disclosing context
- **WHEN** a person lists models outside a conversation or inspects credentials
- **THEN** those operations remain independent of project disclosure and grant no approval.
