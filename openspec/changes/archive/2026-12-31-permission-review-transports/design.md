# Design

## Context

The current provider owns account binding, model metadata, credentials and
actor continuation slots. A submission can carry generated context and an
approval channel without having a human author at the terminal.

## Goals / Non-Goals

Reuse those transports and the existing one-call review outcome. Keep the
UI, model downloads, eval credentials and changes to actor inference outside
this change.

## Decisions

- Use the native [OpenAI Decisions](https://developers.openai.com/api/docs/guides/decisions)
  and [TypeSafe Choice](https://docs.typesafe.ai/) contracts only at fixed
  destinations. Inferring capability from a compatible API label risks
  disclosing the request to an unexpected service.
- Give compatible completions a fresh slot and an attempt-limiting observer.
  Reusing a standing actor could transfer private history or leave review
  data attached to a later turn. Use the current catalog without adding a
  discovery request to each decision.
- Accept only a single closed-set answer. Validate typed response consistency
  and probability mass before acting. Model-authored reasoning is unsuitable
  for display or persistence.
- Opt in at the local admission boundary. A process-wide hook could also
  answer channel or remote submissions.

## Integration contract

The connector owns POST /v1/decisions on api.openai.com and POST /v1/systemone
on api.typesafe.ai. Both use a bearer key. Only fixture builders may replace
those URLs for tests. The first uses an array of named questions and typed
probability entries, the second a question map with criteria and a probability
map. Match the exact verdict question, model and string labels. Missing or
invalid probability entries, refused answers, HTTP errors and incomplete
stream results cannot grant authority. The existing provider remains the
owner of subscription auth and compatible completion endpoints.

## Risks / Trade-offs

- Missing catalog facts or unparseable output → return to the user without
  switching services. Live calibration is separate from a transport test.
- Untrusted action text → encode all evidence as data with a separate policy,
  reserve sensitive actions for the existing human guard and never issue tools.
- Concurrent refresh or key rotation → recheck the bound route and stop
  before a second transport attempt.
