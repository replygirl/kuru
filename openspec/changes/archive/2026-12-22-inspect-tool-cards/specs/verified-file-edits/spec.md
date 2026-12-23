# Spec Delta

## ADDED Requirements

### Requirement: Inspect changed regions in checked snapshots

The connector SHALL group changes in redacted, checked snapshots into contextual
hunks and identify changed portions of paired lines. An oversized preview MUST
sample the changed regions and both sides, count omitted hunks and lines and
allow bounded additional pages from the same checked receipt. Each read MUST
retain the full projection, input, integrity and authority checks.

#### Scenario: Distant edits

- **WHEN** two words change far apart in a text file
- **THEN** two labelled hunks include nearby context and emphasize the changed words alone, with the untouched gap absent.

#### Scenario: Larger than one page

- **WHEN** removals could fill the entire first page of a replacement
- **THEN** the preview includes both kinds of change and counts what is hidden. Later pages reach omitted edits without reading the workspace file.

#### Scenario: Receipt vanishes

- **WHEN** a receipt has been pruned or corrupted since a previous page
- **THEN** the next read reports that the checked diff is unavailable and never substitutes current file contents.
