# source-archives Specification

## Purpose
Define how Kuru validates a bounded compressed source tree and presents its original files for review without extracting untrusted entries to disk.

## Requirements

### Requirement: Inspect all archived files before selection

The archive reader SHALL enforce caller-supplied byte and record limits and expose an in-memory index only after verifying a single complete gzip stream and all physical tar entries.

#### Scenario: An ordinary source tree

- **WHEN** a producer supplies relative regular files and directories within the limits
- **THEN** each file SHALL be available under its relative name with its original bytes
- **AND** a leading global comment MAY be retained as inert metadata

#### Scenario: An ambiguous or unsafe source

- **WHEN** any record is duplicated, references a path outside the tree, aliases a file as a directory, links to another object or overrides payload metadata
- **THEN** the reader SHALL reject the entire archive before exposing any member

#### Scenario: Hidden or excessive data

- **WHEN** compressed or expanded bytes or records exceed a limit, a checksum is invalid, a record is truncated or more data follows either end marker
- **THEN** the reader SHALL fail without returning a partial inventory
