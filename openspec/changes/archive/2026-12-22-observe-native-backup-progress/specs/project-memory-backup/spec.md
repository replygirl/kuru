# Spec Delta

## MODIFIED Requirements

### Requirement: Bounded native operation ownership

Backup, validation and restore SHALL retain native or SQL ownership and bound silence independently in each stage. Checked progress SHALL renew its wait. Native output MUST drain concurrently to EOF with bounded diagnostics. A timer MUST NOT prove completion, reap or directory safety. User output MUST exclude credentials and private record bodies.

#### Scenario: Large progress output

- **WHEN** native validation or restoration emits more progress bytes than Kuru retains
- **THEN** both streams continue draining, completion depends on actual native exit and EOF, and user diagnostics remain bounded without including private bodies

#### Scenario: Cleanup exceeds caller budget

- **WHEN** a deadline or cleanup refusal leaves native work unsettled
- **THEN** Kuru reports uncertainty and retains concrete ownership/exclusion rather than releasing a live stage or treating elapsed time as completion

#### Scenario: A copy or inspection keeps moving

- **WHEN** image files or bytes grow beyond their previous maximum, native output advances, SQL returns rows or completes statements, metadata is hashed, or native cleanup advances
- **THEN** the active operation can exceed a silence interval in total, while unchanged polls give it no more time

#### Scenario: Progress stops or the caller leaves

- **WHEN** an error, cancellation, dropped caller or loss of progress interrupts a private image operation
- **THEN** Kuru awaits checked cleanup or retains the exact child or SQL session, stage and applicable lifecycle and maintenance exclusion through observed cleanup. Accepted or uncertain work is never replayed from missing evidence.

#### Scenario: Cancellation races a SQL result

- **WHEN** Kuru interrupts a running native copy on the retained connection
- **THEN** it allows the cancellation to settle under its own silence check and requires a terminal SQL response and positive finished-command evidence. Missing proof leaves an unpublished private image with an uncertain outcome.
