# Spec Delta

## ADDED Requirements

### Requirement: Shared worktree storage authority

Confirmed linked workspaces for a single resolved project SHALL use the same owner, endpoint path, session lease namespace, maintenance barrier and backup identity. The owner and client MUST independently check the workspace against that exact memory scope. Each driver MUST retain and verify its own workspace before selection or recovery. No operation may grant tool or configuration authority to a different directory.

#### Scenario: Two linked worktrees
- **WHEN** two sessions open different worktrees and a third client reads the main checkout
- **THEN** they see a single memory service generation and the same durable notes, and the session claim and lease checks still exclude a second driver for an already driven session.

#### Scenario: Missing corresponding subdirectory
- **WHEN** a linked workspace maps to a directory absent from the main checkout
- **THEN** the service verifies the existing prefix and both Git records without creating the absent directory and binds its endpoint to the full projected path.

#### Scenario: Different or changed project
- **WHEN** the caller supplies another project's scope or the link changes before driver selection
- **THEN** the request fails without adopting an unrelated owner or releasing an existing session claim.

#### Scenario: Project backup from a linked session
- **WHEN** a linked workspace captures or restores a project image
- **THEN** its native provenance names the shared project and the same absent-target and explicit-remap checks apply as in the main checkout.
