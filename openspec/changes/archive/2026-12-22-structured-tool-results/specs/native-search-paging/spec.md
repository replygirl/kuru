# Spec Delta

## ADDED Requirements

### Requirement: Line paging follows actor delivery

A paged `file_read` SHALL deliver only complete lines that fit the part's allowance. It MUST count omitted lines from the delivered end and set `next_offset` to the first undelivered line or null at EOF.

#### Scenario: A selected page exceeds the actor allowance

- **WHEN** the part follows each next offset through ordinary UTF-8 lines
- **THEN** every projected line, including its original terminator when present, reaches that part exactly once

#### Scenario: The first line exceeds the allowance

- **WHEN** no complete line fits the page
- **THEN** the offset does not advance and the part receives an explicit omission and a way to read the retained text
