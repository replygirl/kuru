# Spec Delta

## MODIFIED Requirements

### Requirement: Stable speaker selection

The runtime SHALL apply the mode's declared precedence for a caller target,
a live focus and automatic selection. The four original profiles SHALL prefer
the caller target, then the live focus. In automatic selection they SHALL
consider only successful deliberators. Current activation outranks an absent
report even at zero. Tied maxima SHALL favor the previous completed speaker.
With no current activation the built-ins SHALL use authored order. When a cold
tie remains, it SHALL choose the first eligible identity in the built-in mode's
authored part order: Self first for IFS, Connection for polyvagal, Desire for
Freudian and Continuity for Jungian, then each mode's next authored identity.
Only when no authored identity is an eligible tied candidate SHALL stable
ascending ID order decide. Turn count MUST NOT change these tie-breaks. The last
completed speaker SHALL persist with session state and old sessions without that
value SHALL remain readable. Selection reasons SHALL identify the actual rule in
the event trace without changing existing speaker-event meaning or peer
authority.

#### Scenario: Equal activations across turns and resume
- **WHEN** the same eligible peers share the highest activation across completed turns or after resuming the session
- **THEN** the previous completed speaker remains selected independently of turn count.

#### Scenario: A different peer has greater activation
- **WHEN** an eligible peer has strictly greater activation than the previous speaker
- **THEN** the higher-activation peer is selected and the reason identifies activation as decisive.

#### Scenario: Cold authored facing
- **WHEN** a fresh session has multiple eligible maximum-activation peers and no previous completed speaker
- **THEN** the first eligible identity in that mode's authored order speaks and the reason is `mode-authored-order`.

#### Scenario: Missing or ineligible prior speaker
- **WHEN** there is no previous completed speaker or that identity is not among the eligible maximum-activation peers
- **THEN** authored mode order selects an eligible maximum before stable ID order is considered.

#### Scenario: No eligible authored identity
- **WHEN** a cold maximum-activation tie contains no eligible built-in authored identity
- **THEN** stable ascending ID order selects one tied identity and the reason is `stable-id-order`.

#### Scenario: Turn fails before completion publication
- **WHEN** speaking fails or is cancelled before publishing completed session state
- **THEN** it does not replace the session's last completed speaker.

#### Scenario: Existing target and focus behavior
- **WHEN** an existing caller target or valid active focus selects the identity
- **THEN** that precedence remains effective and its reason is observable without requiring a new command or setting.

## ADDED Requirements

### Requirement: Turn-local activation governs each speaking decision

The profile SHALL declare how a participant establishes activation, whether
and how an earlier value fades, a fallback when no value is established,
and whether the speaker may pass. Earlier activation SHALL influence a choice
only alongside current evidence for that identity from the same mode and
session. Only a completed turn MAY publish evidence for later turns. A prior
or missing report MUST NOT independently count as a current value.
Every dispatched choice SHALL have one speaker selection event with its
reason and applicable numeric evidence. The speaker-selected hook MAY stop
each choice before publication and dispatch. It MUST NOT substitute a speaker.

#### Scenario: Stale and absent reports

- **WHEN** a participant reports zero during deliberation while another has only an earlier high report
- **THEN** the automatic maximum among reports belongs to the current reporter, including after resume.

#### Scenario: No evidence

- **WHEN** no participating identity supplies evidence this turn and no direction applies
- **THEN** the mode's fallback applies and the event distinguishes missing activation from zero.

#### Scenario: Fading after completed turns

- **WHEN** two profiles apply different fading rules to the same prior and current evidence
- **THEN** their effective rankings can differ reproducibly without waiting for time to pass.

#### Scenario: A speaker passes

- **WHEN** a valid report by the speaker changes the leading identity and the profile allows passing
- **THEN** the runtime checks the next identity and hook, records that choice, uses the new actor's own context and shares the existing budgets. The final speaker appears in the settled session, transcript and output.

#### Scenario: A speaker holds

- **WHEN** the same change occurs under a fixed-speaker profile
- **THEN** the initial speaker continues with no additional selection event.
