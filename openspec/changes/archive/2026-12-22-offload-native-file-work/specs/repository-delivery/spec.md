# Spec Delta

## ADDED Requirements

### Requirement: Review blocking work on shipped async paths

Ordinary lint and tooling SHALL reject a listed direct blocking call in shipped async source in the runtime, connectors, memory, platform and terminal app unless that statement carries a nonempty local reason. Checks MUST include Windows source and Kuru's checked filesystem operations, exclude test-only code and name each violation. Contributor guidance MUST document the audit, remedies and scope limits.

#### Scenario: New checked filesystem call

- **WHEN** a contributor adds an unreviewed listed call in host or Windows async code
- **THEN** the check reports its source and name even on a host where that target branch does not compile

#### Scenario: Local reason

- **WHEN** one statement has a review reason and another has an empty or missing one
- **THEN** the second statement fails independently and an enclosing scope cannot allow both
