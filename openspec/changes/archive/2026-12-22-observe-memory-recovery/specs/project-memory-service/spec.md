# Spec Delta

## ADDED Requirements

### Requirement: Command recovery awaits the selected abandonment outcome

After losing a selected abandonment reply, the CLI MUST await a single checked outcome query under the owner's existing operation safeguards. It MUST return on that outcome without additional polling or a command-wide timer and report success only on exact proof of abandonment.

#### Scenario: Slow conclusive recovery
- **WHEN** a checked query eventually proves the pending abandonment after more than the former command interval
- **THEN** the command reports success without replaying any mutation.

#### Scenario: Owner cannot prove abandonment
- **WHEN** the retained identity is missing, recovery fails, the candidate remains open, a conflict is preserved or the owner reports uncertainty
- **THEN** the command returns the original failure with the recovery evidence and sends no further request to settle that failure.
