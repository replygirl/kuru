## ADDED Requirements

### Requirement: Inert workspace package expectations

A workspace SHALL be able to declare a bounded set of expected package names and exact content digests. Each automatic expectation SHALL enter the manifest for review and identify missing content. A declaration MUST NOT initiate a fetch, install, activation, process launch or permission grant.

#### Scenario: A checkout expects a missing package

- **WHEN** an automatic layer declares an unavailable digest
- **THEN** the review identifies the missing package and digest
- **AND** changing the expectation invalidates the stored approval
