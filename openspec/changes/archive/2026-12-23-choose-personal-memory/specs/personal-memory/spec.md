## ADDED Requirements

### Requirement: Private personal memory choice per project

Each canonical memory project SHALL have an independent private choice. Only an explicit interactive action MAY enable or disable personal memory for that project. Linked worktrees MUST share the same choice. Missing or unreadable consent MUST grant no access. The switch SHALL bind the exact personal scope and store instance. An external recipient additionally requires checked authorization for this project and store.

#### Scenario: A noninteractive launch comes first

- **WHEN** a project has no answer and a headless, scheduled, served or piped request runs
- **THEN** the request cannot enable personal memory, create its store or record an answer
- **AND** the next interactive launch still asks.

#### Scenario: A project has a parent and linked worktrees

- **WHEN** a person enables personal memory in a checkout
- **THEN** linked worktrees use that choice, and a distinct project below it gets its own choice
- **AND** changing either answer preserves the independent parent-discovery limit.

#### Scenario: A store is replaced or restored

- **WHEN** a project's recorded identity or physical instance fails verification
- **THEN** no personal content is admitted on the old answer and a fresh explicit selection is needed.

### Requirement: Informed interactive selection and destination

After workspace review, the interactive session SHALL show a nonblocking offer for an unanswered project and a brief status after an answer. It SHALL support inspection and changes without sending a prompt or adding a conversation turn. Explicit enablement MAY confirm a named, currently verified recipient shown in the offer. Approval MUST fail closed on stale review, changed recipient or unknown identity.

#### Scenario: The first answer covers a shown recipient

- **WHEN** the person enables memory after seeing the current verified recipient
- **THEN** this single answer permits the same recipient on later launches with the same checked store
- **AND** the project no longer asks on startup.

#### Scenario: The recipient or project choice changes while a review is open

- **WHEN** a command attempts to confirm a stale review
- **THEN** the current recipient gets no new authority from that review
- **AND** inspection can present the current state for a fresh choice.
