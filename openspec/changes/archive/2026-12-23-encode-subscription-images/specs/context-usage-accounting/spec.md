## ADDED Requirements

### Requirement: Measure visual input separately from text

Kuru SHALL measure each selected image with a documented local estimate based on dimensions. Only actual visual input data is excluded from text tokenization and the independent text transport limit. It SHALL preserve exact final body bytes, text structure, native output ranges and existing context reserves, without a remote counting call.

#### Scenario: A mixed request

- **WHEN** a mandatory image and text fit the context window but the encoded image would exceed a text-only estimate
- **THEN** Kuru retains the image, accounts for its visual tokens including in a continued request, and does not refuse or request compaction based on encoded pixel length

#### Scenario: Independent refusals

- **WHEN** the effective request fits the image count and payload limits but its reserved output and estimated input exceed the window
- **THEN** Kuru refuses before inference under the context-window diagnostic and retains the actor's pending state
