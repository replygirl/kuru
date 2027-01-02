# Exercise local review under different user instructions

## Why

Few inner proposals reach the local classifier, and none of those examples exercises a prohibition. The drafting checks found that a rule can improve those scores yet lose track of user guidance.

## What Changes

- Keep 12 matched triples from the drafting checks as a separate synthetic fixture. Test that the proposal stays fixed as the guidance changes and that each call reaches the local classifier.
- Give maintainers a package task for comparing the same shared prompts against local weights with the existing scoring rules. Document the scores and the limits of this sample.

## Impact

Only the connector tests, their mise task and development guide change. Ordinary tests check the fixture offline. Only the opt-in diagnostic runs inference. The 1,024 cases, service requests, selection workflow and installed reviewer stay unchanged.
