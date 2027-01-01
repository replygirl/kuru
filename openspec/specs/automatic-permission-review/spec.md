# automatic-permission-review Specification

## Purpose
Define which foreground actions a reviewer can resolve, what it receives and when a human must decide.

## Requirements

### Requirement: Review only unresolved foreground actions

The permission service MUST preserve existing rules, scoped grants, guest
limits, and trust boundaries. Only an eligible default ask in a live foreground
actor turn with a reviewer can be classified. A machine approval SHALL authorize
only the checked invocation once. It cannot mint a grant, answer a user
question, change a profile or approve an unrestricted retry.

#### Scenario: User reserves a decision
- **WHEN** a file, shell or inherited background-shell ask rule applies without an existing grant
- **THEN** only the normal foreground prompt can resolve it and inference receives nothing

#### Scenario: Existing decision
- **WHEN** a deny, allow or applicable remembered grant resolves a request
- **THEN** review consumes no calls and preserves that decision

#### Scenario: Confinement and grants
- **WHEN** a reviewer approves a command
- **THEN** the current shell profile applies, a later invocation has no automatic grant and any exception needs a fresh human answer

### Requirement: Bounded review with safe fallback

A reviewer MUST receive only the local user request, trusted guidance, effective
tool identity, arguments, checked target and relevant shell facts. Incomplete,
sensitive or oversized evidence and ineligible high-impact operations MUST
return to ordinary approval. Auto review MUST bound duration and attempts,
expose content-free outcomes and discard stale replies.

#### Scenario: Uncertain classification
- **WHEN** a reviewer reports low confidence with a supported deeper pass
- **THEN** at most one deeper check is made, within the same deadline and reviewer, and remaining uncertainty asks the user

#### Scenario: Stale or unavailable review
- **WHEN** the mode changes during review, a deadline expires or the reviewer fails
- **THEN** a live caller retains its normal approval choice and a disconnected caller cannot authorize the operation

#### Scenario: Sensitive or risky action
- **WHEN** evidence would need secret replacement or an action would raise its own authority
- **THEN** no reviewer receives the evidence and normal approval remains necessary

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
