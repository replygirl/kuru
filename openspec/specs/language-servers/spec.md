# language-servers Specification

## Purpose

Let parts ask an explicitly configured local language server about project
files they can read. Kuru owns the server process, checks each file location
and treats diagnostics as evidence with a known or uncertain document version.

## Requirements

### Requirement: Owned language server sessions

Kuru SHALL run only configured language server commands, lazily for matching authorized files. Stdio exchanges SHALL be bounded, use checked document coordinates and synchronize changes. Kuru SHALL refuse server requests to change files or execute commands, report unavailable servers separately from other tools, and retain process cleanup ownership through exit or cancellation.

#### Scenario: Matching workspace file

- **WHEN** a part asks about a matching readable file through the permitted tool
- **THEN** Kuru initializes the selected installed language server, synchronizes the document and obtains diagnostics or navigation through its standard protocol

#### Scenario: Failed or missing server

- **WHEN** a configured executable is missing or a server fails the exchange
- **THEN** Kuru reports the unavailable command or request failure without downloading anything, fabricating an answer or disabling unrelated tools

#### Scenario: Unsolicited changes and cancellation

- **WHEN** a server asks to apply an edit while an operation is pending and the caller cancels or exits
- **THEN** Kuru refuses that authority and the owned process is reaped without changing the file

### Requirement: Permission-filtered language queries

Kuru SHALL expose diagnostics, definitions, references, implementations, type information and document symbols through a permission-gated tool for usable configured servers. The tool SHALL require file read authority for the query, omit and count inaccessible response paths, and return bounded output through ordinary tool redaction.

#### Scenario: Denied input or unattended review

- **WHEN** the tool or source read is denied or requires approval in a headless invocation
- **THEN** Kuru refuses before sending the file or starting the process and identifies a required approval when applicable

#### Scenario: Results include an unreadable location

- **WHEN** navigation identifies both a readable file and a denied, protected or external path
- **THEN** only the readable location appears in the result and the omission count is visible
