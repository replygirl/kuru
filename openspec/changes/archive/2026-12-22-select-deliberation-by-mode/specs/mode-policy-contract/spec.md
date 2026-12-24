# Spec Delta

## ADDED Requirements

### Requirement: Mode-owned deliberation

A mode MAY select all, a shortlist or facing-only, and may declare one alternate shape triggered by session usage or a saved preference. Only the declared condition SHALL change the shape. A shortlist MUST state a positive limit, its scope, how an omitted part returns or remains held until addressed, and its late-join policy. Existing modes SHALL keep their original work order and behavior in the absence of new declarations.

#### Scenario: An incomplete or contradictory declaration
- **WHEN** a mode omits a shortlist return rule, requests zero places or requires both direct work and preliminary drafting
- **THEN** the mode is refused before provider execution.

#### Scenario: Shape changes are local to the mode
- **WHEN** a saved choice changes or usage crosses a threshold between turns
- **THEN** a declared matching condition can select its alternate. An unrelated mode keeps its original participation and never incurs a separate model call for the decision.
