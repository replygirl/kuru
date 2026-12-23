# Spec Delta

## ADDED Requirements

### Requirement: Terminal notification preference

The published schema and native parser SHALL accept `ui.notifications`
values `desktop`, `bell` and `off`. The default SHALL be `desktop`. The
setting SHALL follow ordinary configuration precedence and MUST NOT affect
title ownership, focus handling or conversation data.

#### Scenario: Quieter settings

- **WHEN** a layer requests only the bell or silence
- **THEN** Kuru applies that preference after ordinary overrides and managed constraints. Malformed values fail validation.
