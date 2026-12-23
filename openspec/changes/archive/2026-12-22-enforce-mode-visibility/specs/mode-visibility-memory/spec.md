# Spec Delta

## MODIFIED Requirements

### Requirement: Visibility delivery decisions precede peer effects

The runtime SHALL check the actor's knowledge, the existing Peering decision and `VisibilityPolicy::allows_delivery` before enqueuing peer mail or reporting delivery. An unknown or hidden name MUST receive the same unknown-or-ambiguous refusal. A known and forbidden peer MUST retain its truthful refusal. A refusal MUST NOT enqueue mail, invoke a recipient provider or weaken P6 permission enforcement.

#### Scenario: Delivery visibility denial

- **WHEN** a test-only visibility policy rejects an otherwise valid live peer edge
- **THEN** no peer event, mailbox entry or recipient provider request occurs.

#### Scenario: Hidden identity and relationship

- **WHEN** an actor's policy excludes a peer from its knowledge
- **THEN** that actor sees no peer in its roster, relationship members or name, ID and role lookup. The hidden peer does not make a visible match ambiguous.

#### Scenario: Anonymous delivery

- **WHEN** a flow is permitted but the recipient lacks knowledge of the sender or route
- **THEN** the delivery carries the admitted content without the hidden attribution and the person's record retains the true sender.

#### Scenario: Consultation and speaking contributions

- **WHEN** peer mail, the return path of a consultation or a member's contribution is hidden from the speaking identity
- **THEN** that identity receives no such content through the corresponding input, receipt or private append, even if the flow policy selected the recipient.

## ADDED Requirements

### Requirement: Part memory operations require request-scoped authority

Kuru SHALL resolve opaque namespace capabilities from validated mode data and bounded recorded inputs. Profile, engine and actor checks MUST reject foreign private sources and mismatched grants before provider dispatch or usage. Part operations SHALL use the capability to select their own memory and only authorized declared stores. The person retains inspection access.

#### Scenario: Separate readers and writers

- **WHEN** one actor may write a declared store and another may read it
- **THEN** the first may record an entry, the second sees it, and neither gains the reciprocal right or access to the other's private notes or history.

#### Scenario: Recorded state withdraws access

- **WHEN** a declared rule begins withholding a source or flow after a recorded session turn count
- **THEN** later requests use the new decision, identical recorded inputs replay it, and no stored rows or earlier admitted history are deleted.

#### Scenario: Withheld source is absent throughout request assembly

- **WHEN** the selected actor cannot access a source
- **THEN** the source is excluded before the read, fit estimate and provider request. Automatic and manual compaction and their published summaries cannot introduce it. Current inputs and required receipts stay present.

#### Scenario: A forged binding reaches an actor

- **WHEN** an actor receives a capability that disagrees with its identity, namespace, scope, session, phase, memory view or selected sources
- **THEN** it refuses the work before dispatch, usage recording or private access.

### Requirement: Withholding evidence belongs to the person

Each turn SHALL make a content-free record of withheld sources and flows available to the person, including which actor, kind and rule were involved. The record MUST stay out of conversations and provider inputs. The four reference profiles SHALL preserve their existing source selection, namespace layout, speaker choice and dream isolation.

#### Scenario: A denied source contains a unique marker

- **WHEN** the runtime withholds that source
- **THEN** the person's turn record identifies the actor, kind and rule without the marker, and the record does not appear in any part's input or history.
