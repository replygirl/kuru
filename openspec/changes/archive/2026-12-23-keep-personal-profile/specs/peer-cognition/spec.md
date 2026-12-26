## ADDED Requirements

### Requirement: Profile evidence for an authorized turn

The runtime SHALL include only eligible, labelled profile entries within a part's context budget and count eligible omissions. It MUST recheck the selected store, consent and recipient before dispatch. A profile action SHALL preserve its checked author, project and turn. Unreviewed suggestions MUST stay outside ordinary prompts and private tool arguments MUST NOT become reusable project history.

#### Scenario: A mode requires confirmation

- **WHEN** the personal profile holds a pending suggestion, an unconfirmed entry from another mode and a confirmed preference
- **THEN** a reader requiring confirmation receives only the confirmed preference
- **AND** unseen records affect neither the excerpt nor its omission count

#### Scenario: A part suggests a correction

- **WHEN** a reader can suggest a correction but cannot write directly
- **THEN** the proposed change carries the source turn and leaves the current wording untouched
- **AND** an unauthorized or stale target cannot be changed by a guessed reference

#### Scenario: The route changes mid-turn

- **WHEN** the destination changes after a profile read
- **THEN** a follow-up or retry cannot send that material to the new recipient

#### Scenario: Hook authority and private projection

- **WHEN** configured tool hooks rewrite a profile contribution, deny it or return an annotation
- **THEN** the checked hook chain receives the arguments and preserves the tool name and ordinary admission checks
- **AND** project records omit original and rewritten wording, companion text and free-form hook responses while reporting outcomes and annotation omission

#### Scenario: An answer beside a memory call

- **WHEN** a speaker answers and calls a tool in the same completion
- **THEN** the answer stands unless the call is a private or ambiguous memory action
- **AND** text beside such an action is withheld and the speaker is asked once more for its answer
