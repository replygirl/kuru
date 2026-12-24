## ADDED Requirements

### Requirement: Bounded ingress evidence on a state cut

The checked project main state cut SHALL expose a read-only, ordered page of session binding and journal settlement evidence for inbound agent work. It MUST retain the existing row, byte and owner limits. It MUST withhold message bodies, labels, event details and unrelated state. A page MUST NOT confer task access solely because a key matches the machine-generated prefix.

#### Scenario: Separate listing and detail reads

- **WHEN** a listener pages agent evidence while another client changes the project
- **THEN** the evidence and selected detail reads remain on the original committed revision, and a new cut can observe the updates.

#### Scenario: Ineligible view or continuation

- **WHEN** an attachment requests a different history scope, a candidate, a closed cut or a cursor from another cut or projection
- **THEN** the operation fails without returning records.

#### Scenario: Mixed agent and local state

- **WHEN** a matching prefix contains complete ingress records, unrelated local rows and private provider events
- **THEN** the page retains the origin and settlement metadata required for runtime checks, omits private bodies and provides no origin for unrelated rows.
