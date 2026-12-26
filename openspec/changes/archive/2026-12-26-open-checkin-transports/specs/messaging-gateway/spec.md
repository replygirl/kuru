# Spec Delta

## ADDED Requirements

### Requirement: Send one-shot messages without claiming the inbox

A one-shot sender SHALL authenticate the bot installation, preserve the existing destination and send-result checks and avoid claiming the interactive event stream. Inspection of held updates MUST leave them available to the receiver and MUST NOT disclose unrelated message contents or claim a complete queue unless the service supplies one.

#### Scenario: A one-shot sender authenticates

- **WHEN** Kuru begins a send-only launch
- **THEN** the adapter verifies the bot account with its normal credential and authentic API and uses no live event socket
- **AND** different installations cannot share a recipient

#### Scenario: Telegram holds replies

- **WHEN** an installation requests its held stop replies
- **THEN** the adapter checks the oldest unconfirmed updates without advancing the offset
- **AND** returns only addressed off requests with sender, destination and sent time for a fresh authorization check
- **AND** an unreadable or full page cannot silently authorize contact

#### Scenario: No replayable queue

- **WHEN** a Discord or Slack sender opens without the app's live event session
- **THEN** the adapter reports that pending replay is unavailable and never scans private channel history to replace that session
