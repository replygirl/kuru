# parent-memory Specification

## Purpose
Define how a session discovers and reads memory from the directories above its project, how a person limits that selection and how Kuru protects each store.

## Requirements

### Requirement: Discover parents of the memory project

Kuru SHALL inspect only existing parent stores in the active data directory, nearest first, along the ancestors of the verified project memory path. Discovery MUST keep the actual workspace, its tools and its approvals unchanged. Repository configuration and prompt files SHALL have no role in choosing the list.

#### Scenario: Worktrees inside and outside the checkout

- **WHEN** a main checkout and two linked worktrees inspect their parents
- **THEN** all three name the same ancestors. Neither linked checkout lists the main checkout as its own parent.

#### Scenario: A directory has no store

- **WHEN** an intermediate directory has no project memory
- **THEN** inspection passes over it without creating memory, and can find a store farther up.

### Requirement: A private directory choice bounds ancestry

The person SHALL be able to stop or allow inheritance at the current project through `kuru memory parents` and `/parents`. The default SHALL allow discovery. A stop MUST exclude every higher directory, including when the stopped directory has no store. Worktrees SHALL use their shared project's choice. Unreadable or inconsistent choices MUST stop discovery visibly.

#### Scenario: Stop at the middle of the path

- **WHEN** a person sets `stop` and inspects in that directory and a child
- **THEN** both show the stop. The child can still see the middle directory's store. Only a private `allow` at that project restores discovery past it.

### Requirement: Read-only inspection is optional

Both parent commands SHALL show the selected directories, whether each could be inspected and the reason for any omission. A probe MUST bind the exact existing store and use committed read-only access, without electing a service, running an upgrade, acquiring a driver or activating a repository's runtime. A refused parent MUST NOT prevent inspection of other eligible parents.

#### Scenario: A store is in use or unavailable

- **WHEN** a running owner is available, a project is under maintenance, a schema needs an upgrade or an activation record is damaged
- **THEN** inspection uses the checked existing owner where possible and reports unavailable stores by directory and reason. The inspection leaves no reader, new revision or schema change.

#### Scenario: A store changes during inspection

- **WHEN** a project or store is replaced between discovery and opening
- **THEN** the earlier selection cannot authorize a replacement. No missing store is initialized.
