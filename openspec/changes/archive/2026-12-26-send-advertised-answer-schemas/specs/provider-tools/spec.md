# Spec Delta

## ADDED Requirements

### Requirement: Constrain advertised structured answers

Messages and Chat Completions SHALL send a native answer format only for a request carrying a caller's schema when the selected route advertises structured outputs for that model and the original schema fits its documented subset. The final answer MUST still pass local validation.

#### Scenario: Use an eligible native constraint

- **WHEN** a matching catalog advertisement and a compatible answer schema are present
- **THEN** Messages uses `output_config.format` and Chat Completions uses `response_format.json_schema`, preserving the original schema, effort and tool settings
- **AND** offline sizing and dispatch use the same body without a second schema instruction

#### Scenario: Keep advertised capabilities separate

- **WHEN** discovery is absent, a different model advertises the capability, only strict tools are supported or the schema is incompatible
- **THEN** Kuru supplies a schema instruction without selecting a native answer format
- **AND** a different route, a matching model name and a configured assumption cannot supply the missing advertisement

#### Scenario: Avoid disclosure and downgrade

- **WHEN** a request has no caller answer schema
- **THEN** the adapters send no answer constraint or caller schema instruction
- **AND** an explicit invalid-schema refusal never authorizes a downgrade retry
