# Verification

## 1. Foreground authority [critical]

- [x] 1.1 @integration (agent) Exercise the tool host with a deterministic reviewer and private checkpoint store -> Passed `mise run //packages/kuru-connectors:test -- -- permissions::` (19 tests). A checked actor mutation produced the checkpointed file, a denied second call left its contents intact, and both grant lists remained empty.
- [x] 1.2 @regression (agent) Exercise precedence, explicit asks, guest and shell exceptions -> Core provenance test and connector precedence tests passed for path and job rules, saved grants, guest prompts, absent channels, unrestricted shell consent, profile retention and a separate human-only retry.

## 2. Responsive review [critical]

- [x] 2.1 @integration (agent) Drive ambiguity, delayed answers, a policy switch and closed channels -> The scripted reviewer saw a single retry only for uncertainty. Paused-clock tests passed for mode changes and the shared deadline. A closed receiver returned PermissionRequired.
- [x] 2.2 @unit (agent) Exercise evidence and observation handling -> Tests passed for unchanged arguments and usage totals, oversize and secret evidence, protected paths, wrong sources, worker inheritance, a 32-entry history and clearing it. Connector lint and `mise run docs:check` also passed. No live model was used.
