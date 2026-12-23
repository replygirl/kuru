## ADDED Requirements

### Requirement: Names-only project listing for the composer

Composer enumeration SHALL stay under the checked tool root and exclude links, protected names, private state and explicit read or list denials. It MUST offer hidden names, respect ignore rules by default and allow a visible toggle for ignored entries. It SHALL run off the rendering path with bounded work and output. Browsing MUST NOT read candidate contents, activate actor instructions, invoke tools, prompt or create permission grants.

#### Scenario: Ask applies to the later read
- **WHEN** one candidate has an ask rule and another has a matching deny
- **THEN** the first name is visible, the other is counted as omitted and no authority is gained for later reads.

#### Scenario: Include ignored names
- **WHEN** the user includes ignored paths
- **THEN** protected, denied, linked and private entries remain excluded and unreadable or over-limit entries are reported.
