# Spec Delta

## ADDED Requirements

### Requirement: Personal plain terminal preference

The parser and published schema SHALL accept a boolean `ui.plain`. Only the personal user configuration may select it. At interactive startup `--plain` takes priority over `KURU_PLAIN`, then the personal setting. The selected presentation SHALL remain fixed until exit. Without an opt-in the existing full-screen behavior MUST continue.

#### Scenario: Source precedence

- **WHEN** `--plain`, `KURU_PLAIN=1` or the user's `ui.plain = true` selects plain mode
- **THEN** the first line names the winning source and announces plain mode
- **AND** `KURU_PLAIN=0` overrides a personal opt-in unless the flag is present

#### Scenario: Unrelated layers and later edits

- **WHEN** a project, explicit file, managed setting, config edit or session switch supplies another value
- **THEN** it cannot change presentation selected through the personal source or invocation
- **AND** an invalid preference or environment spelling receives an actionable diagnostic

#### Scenario: Redirected streams

- **WHEN** input or output is redirected for an interactive invocation
- **THEN** Kuru refuses with guidance naming `kuru run`
- **AND** noninteractive invocations retain their output contracts
