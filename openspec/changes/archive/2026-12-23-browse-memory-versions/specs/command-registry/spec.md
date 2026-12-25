## ADDED Requirements

### Requirement: Browse project memory privately

The interactive `/memory-history` command SHALL let a person compare revisions, inspect stored note or compaction origins and explicitly review a selective revert. Kuru MUST keep all browser selections and displayed evidence out of prompts, tool results, transcript and composer history. It SHALL preserve the direct writer report at `/memory-history HASH`.

#### Scenario: Compare named revisions

- **WHEN** someone selects a main revision or retained candidate and compares it with another selection
- **THEN** the bounded result identifies both exact endpoints, owners, record kinds and omissions
- **AND** candidate comparisons stay read-only and omit excerpts
- **AND** origin inspection selects the side where the record is present and distinguishes operations, turns and unknown writers.

#### Scenario: Confirm selected work

- **WHEN** someone opens a revert for a part from an earlier main revision to the displayed live head
- **THEN** the browser names each proposed change, supports keeping any current wording and requires individual choices to forget later notes or restore missing ones
- **AND** cancellation makes no change
- **AND** an explicit confirmation presents each outcome, including the individual forget receipts and retained history.

#### Scenario: Selections become stale

- **WHEN** an endpoint changes, a page fails or a previous mutation remains unresolved
- **THEN** Kuru gives safe recovery guidance without silently selecting a newer head, replaying a write or offering candidate publication
- **AND** attempting to open the interactive browser while busy leaves the command in the draft.
