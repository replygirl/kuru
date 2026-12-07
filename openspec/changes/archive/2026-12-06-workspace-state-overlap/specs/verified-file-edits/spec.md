## MODIFIED Requirements

### Requirement: Private bounded mutation checkpoints

Every admitted Kuru-managed `file_write`, `file_edit` and `file_delete` SHALL reserve capacity and durably record a project-bound recovery receipt with bounded before/after snapshots before attempting target mutation. The receipt MUST bind the canonical project, target, operation/turn/call identity and expected source/post state; it MUST reside in the owner-private data directory and MUST NOT become readable through native tools, including when the workspace contains the data directory. Individual snapshots and total retained checkpoint storage SHALL have documented fixed bounds. Capacity exhaustion MUST refuse the promised mutation before it changes the target. No checkpoint SHALL expire or be pruned automatically.

#### Scenario: Capacity is full
- **WHEN** the next write would exceed an individual or project checkpoint bound
- **THEN** Kuru refuses the write with the existing target unchanged and an actionable capacity result.

#### Scenario: Staged bytes and final receipt size
- **WHEN** a replacement stages private bytes or a create needs a final post-publication identity
- **THEN** Kuru reserves the retained stage and worst-case settled receipt size before target publication, and keeps staged payload bytes behind a checked owner-private directory until checked publication.

#### Scenario: Windows access-policy handoff
- **WHEN** a staged file is published on Windows with an ordinary inherited or protected source access policy
- **THEN** its effective DACL is shielded during staging and its source inheritance behavior is finalized on the retained published handle before the checkpoint is marked applied; a failure after publication is reported as uncertain.

#### Scenario: Source access policy changes during publication
- **WHEN** the held source file's owner, group, mode or DACL changes after Kuru captures the staged access policy
- **THEN** a detected change before publication refuses the effect, and a detected change after publication retains an uncertain receipt rather than claiming applied; Kuru does not claim to lock out arbitrary external access-policy writers.

#### Scenario: Create, replace and delete
- **WHEN** Kuru successfully creates, replaces or deletes a checked file
- **THEN** a durable receipt retains enough exact before/after evidence for selected undo after restart.
