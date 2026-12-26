## ADDED Requirements

### Requirement: Independent user prompt origin

User standing instructions, skills and custom commands MUST come from a configuration root selected independently of project inputs. Kuru SHALL withhold user authority from unresolved, workspace-controlled or private-state sources after path resolution and provide visible omission notices. Independent user instructions MUST NOT participate in project claims, source deduplication or project capture budgets. They MUST NOT grant permissions or select policy.

#### Scenario: Standing guidance changes
- **WHEN** a person changes only independently established user guidance
- **THEN** the workspace manifest and saved grant remain valid, and subsequent project changes still require review.

#### Scenario: Overlapping source
- **WHEN** the configuration directory lies within the workspace or a user instruction targets the workspace or private Kuru state
- **THEN** ambiguous content is omitted visibly from user authority, and any independently discovered repository material still goes through project review.
