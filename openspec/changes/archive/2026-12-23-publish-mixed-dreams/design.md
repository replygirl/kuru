# Design

## Context

A project and the selected personal store have separate authenticated owners, candidate handles and main histories. The project completion record already ties a reviewed proposal to a precise candidate revision. A lost owner response requires evidence under the original scope and instance.

## Goals / Non-Goals

Keep the existing session and per-store storage model. Cover normal dreams, retained review and recovery. Avoid a third database, new root service, provider traffic during recovery or a cross-store undo facility.

## Decisions

- Bind a companion candidate to the validated dream. Copying personal summary bodies into the project would violate the privacy boundary. Reuse the existing grant and candidate mutation paths.
- Prepare both checked stores around a single durable decision containing exact identities and revisions. Separate success flags cannot distinguish rejection from a committed decision interrupted between stores.
- Exclude ordinary requests while a decision could be partial. Gate live owners in memory and check durable state at native open or maintenance admission. Reading a decision file on every ordinary operation would add work to all project conversations.
- Recover against exact refs and existing transition evidence. Blindly retrying a promotion could credit another client or duplicate a completed operation. Leave mismatched evidence intact.

## Integration contract

A checked runtime client coordinates the existing owners. Each owner independently validates its own identity, candidate and visibility state. No provider or tool authority enters the service. Bound preparation and keep the original branch and activation evidence through recovery. Update the private contract pin and validate it without the recording variable.

## Risks / Trade-offs

- [Risk] A competing owner, reader or maintenance action enters during preparation. → Cover lifecycle admission and in-flight work with held ownership and bounded exclusion.
- [Risk] A caller disappears after the first transition. → Persist the decision before effects, block partial access and use exact per-store proof on recovery.
- [Risk] Recovery is impossible after identity damage. → Refuse replacement or fresh creation and retain the original decision for repair.
