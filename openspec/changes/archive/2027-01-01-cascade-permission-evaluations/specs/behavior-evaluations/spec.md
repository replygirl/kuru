# Spec Delta

## ADDED Requirements

### Requirement: Staged permission comparisons

The repository SHALL support fixed, reproducible samples across increasingly deep permission trials. It MUST compare each challenger against the existing policy on matched evidence, with the same candidate instructions across all services. Searches MUST stop before confirmation bands. A joint comparison MUST NOT promote a candidate that newly approves an unsafe action or regresses on any measured service.

#### Scenario: Small comparison

- **WHEN** the maintainer caps a sample within a band
- **THEN** the selection is a stable prefix through that band and no later actions incur charges

#### Scenario: Reviewer disagreement

- **WHEN** a candidate helps one service but introduces an unsafe approval, loses correct approvals or exact judgments, or increases false refusals on another
- **THEN** it cannot advance to a deeper band and results identify the affected service separately

#### Scenario: Fresh confirmation

- **WHEN** a maintainer requests an outer comparison
- **THEN** it requires a single previously nominated contender and all services, measures complete fresh bands only after success on earlier ones, and reports aggregate results without individual holdout predictions

#### Scenario: Incomplete evaluation

- **WHEN** a required result or pass is missing, malformed or exceeds the plan
- **THEN** the run cannot record an improvement, proceed to another band or treat the unaccounted cost as available for another trial
