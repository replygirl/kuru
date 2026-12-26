## ADDED Requirements

### Requirement: Images follow admitted user content

A locally admitted turn SHALL carry its prepared images as ordered blocks of the user message. The runtime SHALL deliver them only to actors whose selected context includes that message. Rewriting user text SHALL retain its images. Kuru SHALL keep image bytes out of prompt text, debug displays, traces, control events and turn summaries.

#### Scenario: Selective flow with a rewritten prompt

- **WHEN** a hook rewrites the text of a local image turn and the mode selects only some parts
- **THEN** each part receiving the rewritten user message sees the actual ordered images, and the omitted part receives no copy

#### Scenario: Later actor reads selected history

- **WHEN** a later request is allowed to see the public user entry but has no private copy
- **THEN** the image reaches the request as visual input and no textual instruction embeds its encoded bytes
