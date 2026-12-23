# Spec Delta

## ADDED Requirements

### Requirement: Monotonic process cleanup observation

Retained Unix process groups and Windows Jobs SHALL expose comparable, read-only evidence of root exit and decreasing process membership from their existing checks. A repeated sample or fluctuating population above the observed minimum MUST NOT look like further progress. This evidence MUST NOT grant signal, reap or lock authority.

#### Scenario: An owned root exits ahead of its descendants

- **WHEN** the owner observes root exit while other processes remain
- **THEN** cleanup can recognize a transition without treating it as proof of tree absence

#### Scenario: Repeated process observations

- **WHEN** an owned group or Job reports the same count or a previously reached low after a temporary increase
- **THEN** the evidence stays unchanged until the owner observes a new low or another lifecycle transition

#### Scenario: Final cleanup needs independent proof

- **WHEN** a process observation changes during cleanup
- **THEN** Unix still requires signal-before-reap ownership and a checked final absence observation, and Windows still requires a quiescent retained Job
