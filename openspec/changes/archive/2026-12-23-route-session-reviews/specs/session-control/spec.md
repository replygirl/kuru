## ADDED Requirements

### Requirement: Authorized session reviews

The host SHALL route a tool question or instruction review only to connections authorized for its kind that can display the complete review scope. Drive access and human-presence claims MUST NOT confer review authority. A connection MAY receive single-use authority for one named tool request without access to remembered grants or instruction decisions. The host MUST forward only the first valid answer for each request to its original evaluator channel and tell offered clients it has settled. Absent, incomplete or disconnected review surfaces MUST NOT create a grant or bypass the ordinary permission or trust checks.

#### Scenario: One delegated question
- **WHEN** the original tool reviewer delegates one question to an attached connection
- **THEN** that connection may permit the call once or deny it and cannot grant session or persistent authority, answer a different question or approve a manifest.

#### Scenario: Several answers
- **WHEN** two eligible clients answer the same question
- **THEN** the first valid answer settles it, and both reviewers learn the question has closed without a second effect.

#### Scenario: No reviewer
- **WHEN** no authorized surface can present the complete scope or the last eligible connection leaves
- **THEN** the evaluator reports permission or trust required without granting the request.

#### Scenario: Separate manifest
- **WHEN** a new nested instruction needs trust
- **THEN** only the designated workspace reviewer receives the manifest, with persistence offered only when supported by that review.
