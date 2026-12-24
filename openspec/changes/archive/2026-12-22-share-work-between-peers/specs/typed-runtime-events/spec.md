# Spec Delta

## ADDED Requirements

### Requirement: Attributed peer work

Kuru SHALL retain the acting identity on each tool observation and record each task transfer, result delivery and admitted speaking contribution in a typed, bounded event identifying the true sender and recipient. The movement record MUST omit task and result bodies. Replaying a completed journal SHALL preserve the projected movement and tool evidence without dispatching the work again.

#### Scenario: A handoff is replayed
- **WHEN** an actor completes work for a peer and the same turn is retried by exact identity
- **THEN** the saved sender, recipient and action match the first execution and no second provider request or file change occurs.

#### Scenario: Invalid movement evidence
- **WHEN** a known movement event carries malformed or oversized detail
- **THEN** the public projector withholds the unsafe data. Terminal and headless consumers receive no raw task or result text.
