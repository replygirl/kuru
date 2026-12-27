## MODIFIED Requirements

### Requirement: Deterministic and bounded participation

Before dispatch the runtime SHALL resolve the mode's shape and validate its initial recipients against live eligible actors. Deterministic inputs MAY include a target, focus, relationships, waiting mail, previous speaker, authored order, declared historical activation with its completed turn and missed turns. Skips MUST preserve identity, memory and accepted mail. A grant of a later place MUST respect the declared scope and turn budgets.

#### Scenario: The same pool uses all three shapes
- **WHEN** a mode requests all, a shortlist of one, a shortlist larger than the pool or facing-only
- **THEN** only the named recipients deliberate. Facing-only starts with an eligible speaking choice, without an invented draft or a prior signal counted as current.

#### Scenario: Reentry and direction
- **WHEN** a part misses turns under an addressed-only or missed-turn rule
- **THEN** it can be targeted immediately, returns through the declared rule and never receives an unrequested private draft or a failure for being skipped.

#### Scenario: A mode switches between facing-only and a shortlist
- **WHEN** a turn makes no shortlist decision and a later turn resumes one
- **THEN** only missed shortlist decisions count toward the declared return rule. A no-draft turn can neither put the entire pool on hold before the first shortlist nor release held actors.

#### Scenario: A person addresses one participant
- **WHEN** a turn is addressed directly to a part or relationship
- **THEN** no other part's count of missed decisions changes, and the addressed part's own count is cleared.

#### Scenario: An invited member has waiting mail
- **WHEN** a relationship formed during deliberation admits a member that was skipped and has unread mail
- **THEN** the member receives the person's request and then its mail, in one request.

#### Scenario: Late mail, relationships and explicit peer work
- **WHEN** another actor is addressed or its relationship becomes active during deliberation
- **THEN** only authorized invitations run. An initial bound can admit a late actor. A whole-turn bound includes every distinct deliberating actor, even on a peer task. Advisory consultation takes no place and consumes its normal budget.

#### Scenario: Repeated selection and shared limits
- **WHEN** a stored state and scripted completions are replayed with different completion timing
- **THEN** participant order, join causes, speaker and limit status agree. An exhausted budget records a limit without choosing a different shape.

### Requirement: Selected contribution delivery

The runtime SHALL validate the mode's contribution selection against genuine drafts, speaker inputs and applicable peering and visibility checks. Each admitted item and their combined delivery MUST be bounded. Delivery MUST retain true sender evidence while respecting attribution restrictions. No unselected draft or unrelated private history or note may join the speaking request.

#### Scenario: A restricted set of senders
- **WHEN** a declaration selects two contributors, one anonymous, while other actors supply drafts and private notes
- **THEN** the speaker sees only authorized items with permitted attribution, the runtime records both real senders and malformed selections are refused.

#### Scenario: A draft that does not fit
- **WHEN** the remaining space cannot hold a meaningful part of a selected draft
- **THEN** the draft is left out, and the turn record names its sender and recipient without its text.
