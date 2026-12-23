## ADDED Requirements

### Requirement: Native authorization and transfer progress

Native authentication SHALL distinguish waiting for valid authorization, the permission to dispatch a refresh, and lack of transport progress. Once a request is admitted, crossing an earlier deadline MUST NOT by itself lose a progressing bounded response or abandon an accepted rotation.

#### Scenario: Accepted authorization
- **WHEN** a valid browser callback arrives or an authorized device poll begins within its grant
- **THEN** exchange and publication may finish after the waiting window, subject to cancellation and the existing identity and revision checks
- **AND** malformed callbacks do not extend that window and no new poll starts after device expiry

#### Scenario: Owned rotation
- **WHEN** a refresh starts within its absolute permission and the issuer sends bounded data across the end of that permission
- **THEN** the owner reads through completion or lost progress and reconciles under the lease
- **AND** expiry never permits another refresh send and lost responses never authorize replay

#### Scenario: Stalled issuer
- **WHEN** an authentication endpoint stops sending headers or body data
- **THEN** missing progress still ends the wait without exposing secrets or switching providers
