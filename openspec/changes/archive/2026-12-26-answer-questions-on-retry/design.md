# Design

## Context

The session driver already owns a turn inbox, including on a local retry. The retry path forwards its permission and question channels but loses the inbox used for question capacity and answers.

## Decisions

Start the existing inbox once for a local, attended retry. Keep the durable submission as the source of the prompt, actor and images. Reuse ordinary session and turn checks. Settled and unsafe retries retain their existing admission rules.

## Operational surface

Run the terminal as the originating client of the local session. A headless call or remote relay has no question respondent. No new service, credential or runtime asset is needed.

## Risks / Trade-offs

A reusable or mismatched inbox could accept an answer for the wrong turn. Validate the identity before admission, keep the started guard and test a real retry alongside replay.
