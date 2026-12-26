# Guest tool permission

## ADDED Requirements

### Requirement: Guest decisions use only reviewed rules and a one-time answer

The connector SHALL offer a guest permission service bound to the retained root and reviewed configuration. It MUST continue to honor configured rules and defaults, and MUST neither read nor create a remembered grant for a guest invocation.

#### Scenario: Existing grants on the same workspace

- **WHEN** the person has already approved a matching file for the session or across sessions
- **THEN** the ordinary service honors that grant
- **AND** the guest service on the same checked workspace still needs a fresh decision for an ask rule.

#### Scenario: A one-time grant

- **WHEN** an eligible responder allows the named pending invocation once
- **THEN** only that operation proceeds and the next matching invocation requires another decision
- **AND** a session or persistent answer on the guest path cannot authorize an invocation.

#### Scenario: Rules precede review

- **WHEN** the project allows or denies an invocation under an explicit rule or an effective default
- **THEN** that result also holds for the guest without prompting or inspecting the person's grants.
