## MODIFIED Requirements

### Requirement: Effective-request context fit

Before each inference dispatch, Kuru SHALL estimate the actual effective request with its output reserve, including pending continuations, receipts and eligible historical native groups. Enforce the model window and independent transport limits. Label estimates, sources and actual omission counts. Preserve required input and durable history. Never count remotely or describe a local estimate as an exact provider count or guaranteed upper bound.

#### Scenario: Oversized native continuation
- **WHEN** encrypted pending continuation and matching tool results exceed a small configured window even though visible messages alone appear to fit
- **THEN** the connector refuses before HTTP, preserves the actor-private continuation, and neither tool results nor opaque bytes are silently dropped.

#### Scenario: Remaining space for saved items
- **WHEN** normal compaction and history selection have prepared an ordinary request
- **THEN** the live continuation stays mandatory and earlier private groups are optional
- **AND** the connector adds only complete groups matching the selected history that also fit the final request with its original reserve

#### Scenario: Optional history is omitted
- **WHEN** old visible history must be reduced to fit a request
- **THEN** complete older rows are omitted only from that request, current receipts remain intact, persisted rows remain unchanged, and the reported omission count equals the rows actually omitted.

#### Scenario: Sourced tokenizer request
- **WHEN** the final selected text request uses a supported route and catalog model with a verified encoding mapping
- **THEN** the preflight uses the pinned tokenizer-derived estimate and structural allowance on that final request, labels its provenance and checks it with the output reserve before dispatch.

#### Scenario: Unsupported or opaque request
- **WHEN** the selected request uses an unmapped model, custom Responses base or opaque pending output items
- **THEN** the preflight labels its whole-body byte fallback or mapped-route mixed native estimate respectively, without deleting transmitted pending bytes, changing model choice or adding a remote counting call.

#### Scenario: Optional native groups

- **WHEN** an admitted historical group would exceed the remaining request allocation
- **THEN** Kuru may omit that whole group while retaining ordinary history and SHALL measure and report the actual selected groups and omissions
- **AND** historical groups yield before any older optional history row and never replace required instructions, tool schemas, current user input, live calls, pending bytes or receipts

#### Scenario: Known and unknown model limits

- **WHEN** the window is unknown
- **THEN** a documented, visibly labelled conservative assumption allows inference
- **AND** when mandatory material plus the output reserve exceeds the selected window Kuru refuses before network dispatch

#### Scenario: Native ranges in a mapped request

- **WHEN** the selected connector retains prior output items across pending hops or eligible historical groups
- **THEN** each native range uses the labelled byte heuristic and all remaining serialized text uses the verified local tokenizer plus a structural allowance without modifying the actual request
- **AND** unmapped or custom routes retain a whole-body byte heuristic plus the same allowance
