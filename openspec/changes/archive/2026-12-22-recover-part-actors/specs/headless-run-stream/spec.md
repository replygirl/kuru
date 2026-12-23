# Spec Delta

## ADDED Requirements

### Requirement: Actor lifecycle notices

The runtime SHALL project a typed event for each detected crash, stall, recreation and exhausted count. The terminal and headless Run SHALL show the identity, action, reason and replacement count. Stream JSONL MUST use allowlisted status metadata and the existing gap policy. Diagnostics MUST exclude private work, arbitrary failure bodies and panic payloads.

#### Scenario: Failed and recovered worker
- **WHEN** a worker is lost during a turn that succeeds through another peer or ends in error
- **THEN** the terminal and Run report the loss and recovery decision without changing the public answer, and a completed turn retains its events on exact replay.

#### Scenario: Exhaustion
- **WHEN** the last allowed replacement fails
- **THEN** the exhaustion notice names the identity and loss reason and no further replacement is announced.
