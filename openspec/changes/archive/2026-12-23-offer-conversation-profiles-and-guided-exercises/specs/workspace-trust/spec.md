# Spec Delta

## ADDED Requirements

### Requirement: Reviewed conversation profiles

Kuru SHALL bound and validate named Markdown conversation profiles before selection. A project source SHALL require exact workspace trust bound to its captured identity and contents. An invalid source SHALL be omitted with a safe reason. A file SHALL neither select itself nor override `default`.

#### Scenario: A repository shadows a personal name

- **WHEN** the same name exists in both catalogs
- **THEN** the reviewed project entry has precedence and an unreviewed project entry cannot enter an actor request.

#### Scenario: Invalid or oversized profile

- **WHEN** a source fails a content or size check
- **THEN** the profile is unavailable and the diagnostic identifies the failed check without copying its content.
