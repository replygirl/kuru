# Spec Delta

## MODIFIED Requirements

### Requirement: Owned MCP stderr diagnostics

A configured stdio MCP session MUST keep one independent connector owner for the native child tree, stdin, stdout, stderr, retained workspace capability, request framing and bounded cleanup. Shutdown MUST close admission, attempt clients concurrently and follow observable progress through confirmation or an explicit unconfirmed result. The independent owner MUST retain authority after caller loss or unconfirmed cleanup until checked settlement.

#### Scenario: Native session startup and loss

- **WHEN** a configured stdio server starts
- **THEN** the owner revalidates the original retained workspace immediately before process creation, continuously drains stderr until EOF or cleanup and survives loss of a request future or its parent asynchronous runtime

#### Scenario: Native closure evidence

- **WHEN** the owner closes a stdio transport
- **THEN** Unix consumes group and root signal authority before exact root reap and performs no destructive numeric signal afterward
- **AND** Windows retains Job ownership through tree quiescence

#### Scenario: Stderr is drained and projected before retention

- **WHEN** a stdio server emits more than the diagnostic limit including a recognizable fake credential split across read boundaries, invalid UTF-8, and terminal controls
- **THEN** the server does not block, the human diagnostic is bounded and escaped with the credential replaced, and no raw captured byte reaches runtime metadata, prompts, memory, errors, or debug formatting
- **AND** Recognizable-secret scanning MUST occur on stderr byte chunks before bounded retention. Only a bounded, terminal-escaped human diagnostic tail with saturating byte-count and truncation metadata MAY reach direct CLI stderr. Runtime events, tool errors, provider prompts, memory, serialization, and ordinary error chains MUST contain fixed Kuru-owned status metadata and MUST NOT contain captured stderr, command, arguments, environment, endpoint, response, or raw process error text.

#### Scenario: Owner survives caller and runtime loss

- **WHEN** a request caller or its parent runtime disappears after possible stdin dispatch while a same-group or Job descendant retains stderr
- **THEN** the independent owner disables the session, drains or closes its pipes, performs bounded native cleanup without stale PID authority, and either confirms quiescence or honestly retains ownership

#### Scenario: Shutdown closes admission once

- **WHEN** shutdown races starting, active, and idle aliases
- **THEN** no new alias is admitted after closure, every already-admitted client receives a cleanup attempt, successful shutdown confirms their cleanup, and stalled handoffs are bounded concurrently without summing per-server waits

#### Scenario: Active cleanup outlives a previous limit

- **WHEN** a close advances through lock acquisition, transport closure, bounded pipe progress or shrinking native membership
- **THEN** Kuru recognizes those transitions and waits for the owner or the checked HTTP close response

#### Scenario: No progress toward settlement

- **WHEN** cleanup remains stalled, including repeated unchanged observations or pipe output beyond the progress bound
- **THEN** Kuru stops waiting for that phase, confirms independent cleanup or reports uncertainty, and never replays the request
