## MODIFIED Requirements

### Requirement: Bounded personal availability check

An opted-in interactive Kuru SHALL check only the fixed HTTPS latest-release checksum manifest with fixed non-identifying user agent, a five-second read silence bound, bounded redirects and 64 KiB body. Its owner-only 4 KiB cache MUST store only schema, time, running version, stable latest version and fixed outcome/failure labels. Success and failure SHALL be due after 24 hours, incompatible running version or invalid/future cache evidence.

#### Scenario: Offline or hostile manifest
- **WHEN** the request fails or the manifest is oversized, ambiguous, malformed or does not name exactly one stable host archive
- **THEN** no notice is produced, no authority or installation effect occurs and a bounded failure cache may suppress repeated attempts

#### Scenario: Valid stable newer host archive
- **WHEN** the fixed manifest names exactly one valid stable host archive newer than the running version
- **THEN** at most one bounded advisory names that version and the correct literal Kuru or package-manager upgrade command

#### Scenario: Slow response with continuing progress
- **WHEN** the body arrives over a period longer than one read silence interval with progress inside each interval
- **THEN** the download can finish within the existing byte and redirect limits while a silent connection fails.
