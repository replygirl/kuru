# Verification

## 1. Versioned records [critical]

- [x] 1.1 @integration (agent) write a mixed state batch and a large attributed record through bundled Dolt and fetch their detailed metadata -> The isolated bundled-engine fixture committed 256 state writes by the runtime and 255 named actors in a 60 KiB message, matched all writer lookups and read the earlier membership after a newer change. Its serialized list entry stayed below 512 bytes. An extra byte failed validation.
- [x] 1.2 @integration (agent) inspect old history and malformed metadata including an attempted forged label, unknown hash and invalid state override -> Malformed headers, a label imitating a trailer, altered data, inapplicable state keys and unknown revisions failed the focused checks. A released v1 store upgraded once without changing the prior payload or its history. Its old revision reported unrecorded and its migration reported no mode.
- [x] 1.3 @integration (agent) promote a candidate and verify backup and restore under a fresh owner -> After real interrupted candidate writes, the original receipt was outside the live view until promotion and remained identical afterwards across both uninterrupted and replacement owners. Restoring the captured backup offline into a remapped project reproduced the direct and managed receipts exactly.

## 2. Private service [critical]

- [x] 2.1 @runtime (agent) interleave distinct attributed clients and interrupt a real reply -> The managed backup fixture overlapped two session writes using distinct prompt versions and each retained its own identity. Losing the candidate reply and recovering the exact receipt kept its writer across reattachment, the next mutation and promotion.
- [x] 2.2 @integration (agent) compare receipt fingerprints for different writers and re-run the compiled protocol guard -> A real managed checkpoint with two attributed keys and a runtime message was accepted once. Reusing the request with just one writer changed returned a logical mutation conflict and left history unchanged. Reviewed the 2.13 private pin, including the revision detail projection, and reran it without recording. The exact conditional envelope boundary includes candidate attribution.

## 3. Delivery

- [x] 3.1 @regression (agent) run focused memory regressions, formatting, lint, docs and CoSpec -> 21 focused memory tests passed on macOS with the package-prepared bundled engine. Core and memory formatting, host Clippy, typechecks, Windows-target memory Clippy, docs build and link checks, diff check and strict CoSpec validation passed. The shared cache reported stale predictions and compiled the current inputs. Native Windows and Linux execution and full workspace coverage remain with CI. No live account was used.
