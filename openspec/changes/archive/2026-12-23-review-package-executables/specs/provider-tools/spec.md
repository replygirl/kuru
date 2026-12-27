## ADDED Requirements

### Requirement: Headless file permission outcomes

Direct file access requests using `file_read`, `file_write`, `file_edit` or `file_delete` SHALL return distinct permission outcomes for a required approval and an explicit denial. A personal package or hook MUST NOT change that decision.

#### Scenario: Required approval and explicit denial

- **WHEN** a caller invokes a file tool without a reviewer or against a deny rule
- **THEN** Kuru leaves stdout empty, exits with status 3 and returns the tool, message and corresponding `permission_required` or `permission_denied` error in the final JSON line on stderr
- **AND** no refused effect occurs
