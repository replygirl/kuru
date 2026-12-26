## ADDED Requirements

### Requirement: Retain the full private tree during Unix shell launch

A restricted Unix shell SHALL exclude the enclosing Kuru data tree even when the selected local user's private directory is deeper. Launch SHALL preserve the verified path identities across the native handoff. The owner SHALL retain private, configuration and scratch directory reservations through command cleanup.

#### Scenario: Named local profile
- **WHEN** a restricted shell starts inside a workspace containing the shared data tree
- **THEN** it can read an ordinary workspace file but cannot read the original user's files or either named user's files.

#### Scenario: Stale handoff
- **WHEN** a checked data tree, selected leaf or existing prefix changes before the Linux launcher attaches
- **THEN** the launcher refuses the stale handoff before reporting the command ready.

#### Scenario: Cancellation
- **WHEN** an owned worker is cancelled after a restricted launch
- **THEN** it keeps the directory reservations until the process group is retired and removes the command's scratch before announcing cleanup.

### Requirement: Keep the Linux launcher image private to the host

Production Linux shell dispatch SHALL grant execution to system images only. Enabling test support MUST NOT grant an extra executable to an application or SDK host. Only the explicit platform fixture entry may grant its own image for native controls.

#### Scenario: Product built with test support
- **WHEN** a restricted command invokes the host executable outside the allowed system path
- **THEN** the kernel denies execution even if the product was built with test support.

#### Scenario: Isolated native probe
- **WHEN** the process fixture runs its thread or socket controls under the restrictive policy
- **THEN** the fixture executable can start its own probes and observe the enforced restrictions.
