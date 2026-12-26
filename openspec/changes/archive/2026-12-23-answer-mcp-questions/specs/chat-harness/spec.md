## ADDED Requirements

### Requirement: Confirm human responses privately

The original terminal SHALL identify the server asking for input and let the person edit and confirm a form, decline it or dismiss it. No response grants permissions. Kuru MUST display the complete target URL before accepting link consent, use the desktop handoff only on explicit agreement and keep question responses out of history, ordinary events and control clients.

#### Scenario: Edit before sharing

- **WHEN** a person types an answer, changes it and explicitly confirms the displayed response
- **THEN** only the confirmed valid fields reach the requesting server, with no default answer, echoed private response or change to the underlying draft.

#### Scenario: Decline or dismiss

- **WHEN** the person declines, dismisses or cancels a pending interaction
- **THEN** Kuru shares no answer or authorization, and the approved call either receives the corresponding action or settles through existing cancellation.

#### Scenario: See the destination

- **WHEN** a link arrives in an active call
- **THEN** Kuru shows the alias, host and full URL without prefetching, and an incomplete frame, paste, dismissal or detached terminal cannot authorize navigation.
