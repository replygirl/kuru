## ADDED Requirements

### Requirement: Bounded standalone mode definition
Kuru SHALL parse one bounded, closed TOML document per standalone mode. Its distinct mode and part identifiers MUST determine stable identities independent of display and location. The file MUST express every supported statement, preserve explicit absence and identify defaults, wrap speaking instructions and satisfy the ordinary validation rules. A refusal MUST identify its source, statement and rule without activating the mode.

#### Scenario: A file expresses a complete profile
- **WHEN** an author names the parts, roles, instructions and explicit policies of a standalone mode
- **THEN** resolution uses the same policies as a built-in, fills omitted choices, keeps explicit absences and prepends the complete equal-peer instruction to every voiced part.

#### Scenario: Unsafe or ambiguous definitions
- **WHEN** a file exceeds a bound, claims a built-in, introduces unknown fields or an invalid policy, or conflicts with a definition of the same identity
- **THEN** Kuru names the affected sources and rejects the definition without granting authority or preventing unrelated modes from working.
