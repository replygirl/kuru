## ADDED Requirements

### Requirement: Checked local image attachments

Kuru SHALL authorize each explicit project-relative image under the same file-read rules, retained root and regular-file checks as ordinary reads. It SHALL bound bytes before decoding one file at a time through the shared image preparation path and report any reduction. Selected pixels SHALL come from the reviewed capture. An ordinary mention, pasted path, prompt or tool output SHALL NOT cause an attachment read.

#### Scenario: File authority changes during review

- **WHEN** a file-read decision is denied, requires unavailable review, or its authorized target or workspace changes before capture
- **THEN** Kuru refuses the selection and withholds the file contents

#### Scenario: Content and dimensions

- **WHEN** a person selects image data under an unrelated filename extension
- **THEN** Kuru identifies it by content, reports original and reduced dimensions when scaled and refuses unsupported, animated, invalid or over-limit input
