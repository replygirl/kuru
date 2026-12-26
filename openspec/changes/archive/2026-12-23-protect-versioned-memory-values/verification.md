# Verification

## 1. Identity and admission [critical]

- [x] 1.1 @integration (agent) Exercise a plain store with a provider that must never be called -> `owner_admission_checks_the_key_before_startup_and_ignores_plain_identities` verified plain data and zero native-provider calls, including after the creation policy changes.
- [x] 1.2 @integration (agent) Reopen a sealed store with missing, denied, unavailable, wrong and correct keys -> The same cold-owner fixture rejected missing, denied, unavailable and wrong keys before changing the image. A correct recovery reopened the retained revision. The first-use and interrupted-enrollment tests use a private fixture provider only.
- [x] 1.3 @unit (agent) Swap ciphertext fields and identities, truncate frames and alter bytes -> `encrypted_fields_reject_other_addresses_stores_and_malformed_bytes` refused position and scope mismatches, malformed frames and altered bytes. Debug output and the stored identity held no recovery material.

## 2. Versioned content [critical]

- [x] 2.1 @integration (agent) Exercise real history, candidate promotion, retained private records, labels and typed payloads -> Plain and sealed checkpoints, exact request retry, composer input, historical cuts, images, accounting and authorship passed. Checked layout moves, edit evidence, classification recovery, nested digest changes and selective revert agreed at the retained revision.
- [x] 2.2 @equivalence (agent) Compare owner search, recall and export with a plaintext fixture -> Human and actor search passed the same typed, tool, continuation, hidden-row, summary and transcript assertions against plain and sealed stores. Structured human export returned the image bytes. Query plaintext and markers were absent on disk after close.
- [x] 2.3 @integration (agent) Open older schemas, verify upgrade and historical access -> The full publication-record correctness group passed on the bundled engine. `sealed_legacy_upgrade_retains_full_utf8_labels_and_private_history` read the original v7 label at 1,024 UTF-8 bytes, including a final multibyte character, through v15. The same fixture then read the pre-v7 message through the public transcript. That first returned the sealed bytes as the message, because one legacy reader skipped the cell codec, and passes since the reader uses it. Preserved SQLite stayed unchanged.

## 3. Native backup [critical]

- [x] 3.1 @integration (agent) Independently verify a sealed native backup then restore and remap in a fresh directory -> `sealed_values_survive_promotion_history_and_native_image_remap` rejected a stripped descriptor, unavailable provider and wrong recovery without publication, then verified and remapped using recovery alone. Historical, candidate, current and search reads matched.
- [x] 3.2 @integration (agent) Inspect sealed fixture bytes and receipts -> The bundled-engine fixture scanned the closed original, native backup and restored data for marker variants and the recovery value. No matches. Captured and verified receipts compared equal, with the existing metadata-only fields.

## Scope and interventions

On macOS arm64 the package prefetch task prepared each current supervisor before the real engine checks. The first combined run passed 37 cases, left one measurement ignored and stopped twice in fixture setup. A placeholder transcript namespace failed the canonical-project check. Rewriting the intentionally damaged manifest via ordinary record publication created an extra staging directory rejected by exact-inventory validation. Both checks now preserve those guards and exercise their intended inputs. The next 17 checks passed, including all expanded history and search cases. The final 27 passed, including native backup, the sealed held-message transition, the newer-schema and interrupted-DDL fixtures, and the existing private protocol pin without regeneration. Counts overlap.

The native credential provider was simulated in private directories for these storage tests. No account login, real credential access, remote publication, coverage or native Windows or Linux execution ran here. The closed-image scans check literal UTF-8 and UTF-16LE variants and are paired with authenticated reads of real SQL records. First-use terminal controls, conversion publication, forced process death and update acceptance belong to the later activation work.

Host and Windows-target memory lints, typechecking, repository tooling, formatting, Cospec managed-file checks and documentation build and links passed. Two fixture-only error assertions were simplified following Clippy feedback. The repository formatter normalized the updated dependency declaration before the final pass.

## Integration checks on 2026-12-26

The integrated macOS run included the digest correction and selection, sealed delivery, departed endpoint and startup budget fixtures. The tests passed against the current value codec, checked route and seal expectations. Host Clippy passed for all memory targets.
