## ADDED Requirements

### Requirement: Retained A2A origin

Inbound A2A sessions and turns SHALL retain a checked conversation binding under the project. Turn metadata SHALL distinguish ingress from ordinary calls and preserve role, status time and interruption evidence with the authoritative turn. Exact reuse MUST match the retained context, role, prompt and endpoint. Historical entries without ingress proof MUST remain readable locally and ineligible for inbound reuse.

#### Scenario: Wrong origin

- **WHEN** a caller presents a different role, target, context binding or non-ingress origin against a retained message
- **THEN** an answer cannot be recovered by matching the local identifier or session name alone.

#### Scenario: Interrupted delivery

- **WHEN** an inbound request stops before or after possible dispatch
- **THEN** the checked settlement preserves interruption and any uncertainty, admits a fresh message after cleanup and prevents automatic replay of the interrupted work.
