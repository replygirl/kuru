# Spec Delta

## ADDED Requirements

### Requirement: Inspect a visible public exchange

The interactive terminal SHALL let the reader inspect an exchange through its visible number, speaker label or activity metadata. The detail SHALL identify the selected exchange using public data and keep the draft, existing copy selection behavior and tool controls usable.

#### Scenario: Reading an earlier exchange

- **WHEN** the reader clicks the speaker or number on an earlier exchange
- **THEN** the detail shows that exchange's public context, omits unavailable facts and closes without switching sessions or submitting text.

#### Scenario: Target moved or covered

- **WHEN** a new projection, resize or blocking prompt supersedes a target
- **THEN** the former coordinates cannot open a different exchange or act through the prompt.

### Requirement: Inspect a sidebar part

The interactive terminal SHALL highlight the chosen sidebar part and show its role and latest attributable public contribution in this session, with an explicit empty or unavailable state. Inspection MUST leave runtime focus, private history and the public transcript unchanged.

#### Scenario: Part selection is local

- **WHEN** a reader clicks a part on the roster at welcome or during a conversation
- **THEN** its stable identity determines selection and public reply attribution even if labels overlap. The selected part remains distinct from activity and addressed recipients.

#### Scenario: Changing context during inspection

- **WHEN** the session or roster changes during a lookup
- **THEN** no stale result can appear under a different part or conversation.
