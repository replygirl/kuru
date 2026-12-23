# Spec Delta

## ADDED Requirements

### Requirement: Added input at a scheduled request

The runtime SHALL offer waiting messages at an existing deliberation batch or speaking request, including the request following settled tools. The flow policy chooses among those recipients, subject to explicit input visibility. Apply pre-turn checks and rewrite provenance under the same operation. Preserve budgets, active requests and external effects. The turn MUST never pause to await user input.

#### Scenario: Mode-directed delivery
- **WHEN** two policies select different eligible recipients for the same correction
- **THEN** only each policy's chosen next requests receive the correction. Invalid recipients never receive it. No additional part, round, tool call or budget is granted.

#### Scenario: Tool in progress
- **WHEN** a message arrives while a tool is running
- **THEN** the tool settles once. The next eligible request includes the checked message alongside its ordinary results.

#### Scenario: Deny or rewrite
- **WHEN** the pre-turn hook denies or rewrites text
- **THEN** denial leaves the current turn running without that message. A rewrite sends only the replacement, including on later history reads. Original text remains the public user entry.
