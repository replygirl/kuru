# Design

## Context

The existing owner, maintenance permit, project startup lock, joint publication gate and native lifecycle leases already exclude disconnected work and serialize destructive moves. The conversion worker can build and validate a full encrypted history without writing a plaintext copy.

## Goals / Non-Goals

Make explicit existing-store conversion recoverable. Keep project switching, key enrollment and unrelated private data out of the publication record. Continue to support the existing plain and sealed open paths. This step makes no secure-erasure promise and exposes no agent or protocol conversion command.

## Decisions

- Acquire the existing maintenance permit and pin the canonical project. Hold the verified startup lock and joint gate across reconstruction and both renames. Revalidate the selected workspace immediately before effects and check the exact old and new roots before each move and disposal. Avoid asking an attached writer to replace its own database.
- Record one operation ID and exact native directory identities in the existing control file. Derive the only permitted sibling names from the checked project hash and operation ID. Preserve the preceding legacy suppression bit exactly. Older builds fail closed on unfamiliar pending control fields. Plain projects gain no additional filesystem probe.
- The selected active directory is the decision. Before the protected entry occupies the active name, the old identity wins. A startup holding the lock can put it back from its exact retained name and discard a proved, unpublished private stage. Once the protected identity occupies the active name, retry verifies that replacement under its authenticated key before finishing any retired-tree deletion. Unfamiliar identity combinations cannot authorize cleanup.
- Keep the old live store instance and translate logical revisions through the verified history map. A restore retains its independent remap authority. A separately saved backup or SQLite source remains under its previous policy.
- Keep blocking file access on awaited workers where practical. Keep each final identity verification and guarded native move together. Observe bounded SQL silence and wait for both owned engines to retire before publication.

## Risks / Trade-offs

[Loss between renames] → Record intent before moving. Preserve the original and have only its verified identity return to the active location.
[Failure after publication] → Reopen the installed project and keep its plaintext predecessor tracked. An explicit retry verifies the protected owner before deleting the exact retired name. Never claim successful sealing while it remains.
[Other retained project trees] → Refuse unresolved staging and recovery material before conversion. Report the interruption instead of silently including unrelated trees in the cleanup.
[Extra disk] → Reconstruction needs room for a second, protected store. Leave the original intact on build or verification failure.

## Integration contract

The facade accepts project-bound open options and a checked workspace. The key path reuses the verified directory key, with the first-use recovery handoff outside the memory service. Native tests use isolated stores and a synthetic key provider. Exercise interrupted reconstruction, each rename, final removal and retries under the same managed owner guards.
