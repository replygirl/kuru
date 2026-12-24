## ADDED Requirements

### Requirement: Human-only MCP progress

The runtime SHALL publish only bounded progress for the matching pending tool to the operator's activity view. The preview MUST remain independent of provider requests, tool observations, durable histories and final results. A slow terminal MUST NOT block protocol service.

#### Scenario: Observe work before settlement

- **WHEN** an interactive tool reports progress and then finishes
- **THEN** its pending card shows the progress, the terminal receives its settled outcome, and no progress or completion from another call changes that card.

#### Scenario: Same model-visible result

- **WHEN** a tool gives the same final result with or without progress notifications
- **THEN** the next model request receives the same settled tool content and no progress metadata or notification text.
