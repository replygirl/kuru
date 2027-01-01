# Verification

## 1. Credential and choice contracts [critical]

- [x] 1.1 @integration (agent) Send real requests to local HTTP fixtures for both decision shapes -> Passed both loopback wire contracts. The requests used POST, the two correct paths, different fake bearer tokens, the exact evidence, model and choice schema. No real accounts used.
- [x] 1.2 @unit (agent) Exercise malformed, refused, contradictory and low-confidence outputs -> Tests rejected inconsistent probabilities, bad labels, duplicates, mismatched models, insufficient confidence, refusals, partial usage and ambiguous completion output.

## 2. Isolated provider inference [critical]

- [x] 2.1 @integration (agent) Exercise a compatible provider and controlled subscription route -> A real subscription fixture observed one Responses request using its synthetic login with an empty tool list and no stored actor state. Chat sent minimal and then medium for ambiguity. Its 429 made no further request.
- [x] 2.2 @regression (agent) Check selection and effort boundaries across catalogs -> The model table test passed for subscription and official Messages choices, custom endpoints, unknown effort levels, mismatched routes, demo and unresolved models. Managed settings are checked before dispatch.

## 3. Local intent [critical]

- [x] 3.1 @integration (agent) Exercise a local actor submission with an attached reviewer and the ordinary driver path -> The control driver used the real admission queue, approval channel and ToolHost service. Only the ordinary local draft with an invitation was classified. Remote, expanded and uninvited requests reached the normal prompt.
- [x] 3.2 @regression (agent) Run existing connector and runtime controls and check the documentation -> Passed 178 provider tests (one ignored live test), five driver tests, the async cleanup guard, connector and runtime lint and docs:check. Six focused adapter tests and six driver and guard tests passed again after final edits. Live network inference was intentionally excluded.
