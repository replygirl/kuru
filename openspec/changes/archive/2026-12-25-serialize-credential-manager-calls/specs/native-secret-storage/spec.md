# Spec Delta

## ADDED Requirements

### Requirement: Operations on different records do not disturb each other

Kuru SHALL keep its own native credential calls from overlapping on a host whose credential facility can lose concurrent updates to different records. The exclusion MUST cover every Kuru process of the same user, and MUST end when its holder finishes or exits.

#### Scenario: Several aliases change at once on Windows
- **WHEN** threads or processes create, replace and delete records for different aliases at the same time
- **THEN** every created or replaced record reads back exactly, and no deleted record remains or returns

#### Scenario: A process exits during a credential call
- **WHEN** a Kuru process exits while it holds the exclusion
- **THEN** the next credential call proceeds, and the existing manifest recovery settles any interrupted publication

#### Scenario: The exclusion cannot be obtained
- **WHEN** the operating system refuses the shared exclusion object
- **THEN** Kuru makes no credential call and reports the native store as unavailable, not as a changed or missing credential
