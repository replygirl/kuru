# Spec Delta

## MODIFIED Requirements

### Requirement: Lifecycle-hook schema parity

The native configuration parser and published `configuration.v1.schema.json` SHALL accept the same strict bounded hook tables for `pre_turn`, `post_turn`, `pre_tool`, `post_tool`, and `speaker_selected`. Arrays SHALL retain declaration order and follow existing layer replacement and managed-constraint semantics. Omitted `timeout_ms` and `max_total_ms` MUST remain distinguishable from explicit elapsed-time limits.

#### Scenario: Optional timing policy

- **WHEN** both timing fields are omitted
- **THEN** neither default inserts an elapsed-time limit and per-command silence applies
- **AND** explicit values including 5,000 and 120,000 milliseconds remain elapsed-time limits in effective configuration and reviewed authority

#### Scenario: Validated hook fields

- **WHEN** either path validates a hook entry
- **THEN** each entry SHALL contain only the documented command, argument, optional bound fields and, for tool events alone, an optional `matcher` table with a required `tool` glob and an optional exact MCP `alias`
- **AND** both paths MUST reject unknown events or fields, empty commands, invalid arguments, unsupported result options, malformed matchers, and values outside the documented count, byte, or duration bounds before hook activation
- **AND** native validation SHALL name the event and entry for an invalid matcher and reject an unconfigured MCP alias

#### Scenario: Documented hook chain is accepted

- **WHEN** a documented ordered pre-tool and post-tool chain is parsed from TOML and its JSON-equivalent is checked against the published schema
- **THEN** both accept the same entries, bounds, defaults, and declaration order

#### Scenario: Invalid hook authority is rejected

- **WHEN** a hook entry contains an unknown field, an empty command, or an out-of-range output limit
- **THEN** native validation and schema validation reject it before workspace review or process startup

#### Scenario: Unsupported hook matchers

- **WHEN** an entry uses an empty pattern, unsupported glob syntax or a matcher on a turn or speaker event
- **THEN** native and schema validation both reject it
