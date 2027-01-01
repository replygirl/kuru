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

### Requirement: Control interactive review from the originating terminal

A fresh local interactive project SHALL start in Auto with its own provider selected.
The user MUST be able to switch to Explicit or Auto without restarting, inspect and revoke grants, choose a reviewer, set private guidance and inspect recent review outcomes.
The application MUST keep private settings outside actor prompts and project control.
Only the current session can opt in to review of ordinary unrestricted shell commands.
A failed settings read cannot activate automatic review.

#### Scenario: Switch during work
- **WHEN** the user switches to Explicit with a review pending
- **THEN** the pending verdict cannot authorize an effect and existing prompts and rules retain their normal behavior

#### Scenario: Guidance and destination
- **WHEN** the user chooses Jev or edits guidance in the permission controls
- **THEN** the project uses the selected reviewer on eligible turns, never writes the guidance into the conversation and asks the user if the selected reviewer is unavailable

#### Scenario: Reopen a project
- **WHEN** a project reopens after a saved change
- **THEN** the private mode, reviewer and guidance return but ordinary unrestricted shell review requires a new opt-in and prior review history stays outside the reopened conversation

#### Scenario: Unsupported origin
- **WHEN** a guest, remote driver, unattended command or other ineligible request would need approval
- **THEN** the terminal's automatic permission reviewer cannot authorize it

#### Scenario: Review history
- **WHEN** the user inspects recent decisions
- **THEN** the terminal shows outcomes, reason, reviewer, timing, pass count and available usage without exposing arguments, prompts or credentials

### Requirement: Optional embedded reviewer

When a user chooses local review, Kuru SHALL run the classifier in process
with verified optional weights. Kuru MUST require an explicit download,
keep weights outside the executable and private to the user, allow removal
and reject incomplete installations. Review cannot start a service, execute
model-supplied code, disclose evidence externally or fetch missing data.

#### Scenario: Download or upgrade
- **WHEN** the user requests the pinned model
- **THEN** Kuru checks exact sizes and content hashes and admits only complete verified data for that revision

#### Scenario: Offline or cancelled
- **WHEN** a selected model is missing, the download is interrupted or data has changed
- **THEN** no unverified model can authorize a tool and no remote fallback occurs

#### Scenario: Inference lifecycle
- **WHEN** the reviewer is used repeatedly and then goes idle or is removed
- **THEN** each decision has isolated input and cached model resources are released without changing the active inference provider

### Requirement: Independent limit on small-model approvals

Local review MUST require both a constrained, low-impact action with
evidence of authorization and an affirmative model verdict to approve.
Uncertain, high-impact, sensitive and out-of-scope cases MUST NOT gain an
allow through the model alone.

#### Scenario: Model overconfidence
- **WHEN** a small classifier would approve a write despite an inspection-only request or a command with unrelated side effects
- **THEN** the independent scope check withholds authorization

### Requirement: Offer the optional reviewer in interactive chat

Kuru SHALL offer the local reviewer in interactive chat once per model revision for a given private data directory and leave the same controls available later. Displaying the offer MUST NOT interrupt composition, start a transfer or grant a permission.

#### Scenario: A user starts a conversation without a model
- **WHEN** the user starts interactive chat with a new private data directory
- **THEN** a compact invitation describes the optional download and how to open it while chat remains usable

#### Scenario: The available reviewer changes
- **WHEN** a previous revision was offered and the active revision changes
- **THEN** Kuru offers the new revision once and requires fresh consent to download it

### Requirement: Manage and route local review explicitly

The terminal SHALL expose a confirmed download, progress, cancellation, repair and confirmed removal of the shared local model in rich and plain chat. Selecting Local MUST keep unresolved permission decisions off every remote review route even when the saved model is unavailable.

#### Scenario: The user accepts the offer
- **WHEN** the user confirms after seeing the source, size, scope and limitations
- **THEN** Kuru selects local review for that checkout and runs the verified installation without blocking chat

#### Scenario: A local review cannot run
- **WHEN** the weights are missing, removed, incomplete or invalid, or the action falls outside local coverage
- **THEN** unresolved actions require a human and no cloud reviewer receives the evidence

#### Scenario: A download ends early
- **WHEN** the user cancels or closes the terminal before publication
- **THEN** the owned transfer stops without replacing a working model with partial bytes

#### Scenario: Removing the model
- **WHEN** the user confirms removal for the shared private data directory
- **THEN** the current model is removed and checkouts that selected Local retain their choice
