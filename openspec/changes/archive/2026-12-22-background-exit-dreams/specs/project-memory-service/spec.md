# Spec Delta

## ADDED Requirements

### Requirement: Same-generation client handoff

A client handing off work SHALL keep its attachment until a successor has joined the same live owner generation and confirmed its own session admission. Handoff MUST NOT elect, provision, grant a driver by itself, or retry on a replacement generation.

#### Scenario: Missing or replaced owner
- **WHEN** a handoff finds no published endpoint or a different service generation for the same project
- **THEN** admission fails without starting a service, opening a local store or writing project state.

#### Scenario: Existing owner
- **WHEN** the successor authenticates to the expected generation
- **THEN** it receives an independent writable attachment and must separately claim the unchanged session through normal driver checks.
