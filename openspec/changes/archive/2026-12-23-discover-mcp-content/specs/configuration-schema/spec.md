## ADDED Requirements

### Requirement: Resource and prompt permission selectors

The parser and published schema SHALL accept distinct MCP resource and prompt selectors with a server alias and respectively a URI pattern or an exact original prompt name. Only resource patterns expand `*`. They SHALL use the ordinary permission precedence and default to allow on a trusted enabled server when no rule applies.

#### Scenario: Exact alias and kind

- **WHEN** a resource rule covers a URI prefix and a prompt rule names a prompt
- **THEN** the evaluator applies each rule only to the matching kind, alias and original identity, with deny winning over ask and allow

#### Scenario: Invalid selector

- **WHEN** an alias or identity is missing, empty or mixed with fields for another kind
- **THEN** the parser and schema reject that selector
