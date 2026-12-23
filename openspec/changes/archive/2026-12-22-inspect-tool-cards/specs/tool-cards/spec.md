# Spec Delta

## ADDED Requirements

### Requirement: Navigate selected calls and inspect retained results

A collapsed card SHALL summarize the call in one line with its target, outcome
and available result size where known and public. Selection in either direction
MUST bring the selected card into view. Expansion SHALL present retained
external results by shape and visibly mark hidden detail, with a way to read
more. Card controls MUST preserve the draft, modal priorities and privacy and
MUST NOT dispatch a tool or recover private output.

#### Scenario: Read external results

- **WHEN** a user opens a search, listing, file, shell, web or MCP card
- **THEN** results show matching lines, paths, pages, status, streams or structured values as appropriate. Unrecognized output stays readable and tabs preserve indentation.

#### Scenario: Focus and privacy

- **WHEN** a user selects an earlier call, expands it, resizes and advances to a later one
- **THEN** each selection scrolls into view at practical terminal sizes without editing the composer. Private calls reveal no arguments, target, result or private cursor.

### Requirement: Read settled changes during a turn

An expanded mutation card SHALL read its checked diff once the call settles,
including while its turn is still running. Context, removal and addition rows
MUST use theme roles and expose change signs and inline emphasis without color.
Recognized file names SHALL select the conversation code classifier. Unknown
file types MUST retain plain diff styling.

#### Scenario: A later call is still running

- **WHEN** a terminal user inspects a settled edit during other work
- **THEN** the checked hunks are readable and any later page remains bound to that same session, card and receipt.

#### Scenario: Named and unknown file types

- **WHEN** source comments, keywords and strings change
- **THEN** both themes distinguish tokens for recognized files and retain the signed rows and inline emphasis with an unsupported file type or disabled color.
