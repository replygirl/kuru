# Spec Delta

## ADDED Requirements

### Requirement: Use only the selected permission reviewer

Kuru SHALL bind each automatic review to the selected recipient. It MUST
keep subscription, API key, configured endpoint and explicit Jev routes
separate, submit no tools or actor history and fall back to a human
when the active route cannot review. Transport errors cannot spend a
second inference attempt or select another recipient.

#### Scenario: Native choices
- **WHEN** the selected route is the official OpenAI Responses API with an API key or the user explicitly selects Jev
- **THEN** the matching choice endpoint receives one bounded request with its own credentials and uncertain, refused or inconsistent answers require a human

#### Scenario: Isolated completion
- **WHEN** a supported provider without a native choice route assesses a proposed action
- **THEN** a tool-free request uses the selected provider, a small suitable model when available, the lowest known applicable effort and only a supported higher effort for ambiguity

#### Scenario: Terminal origin
- **WHEN** a foreground submission explicitly attaches review
- **THEN** the reviewer receives the original user text and cannot acquire authority from an expanded prompt, relay, stored retry or image-only request
