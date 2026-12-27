# Verification

## 1. Project authority [critical]

- [x] 1.1 @integration (agent) Exercise first-use admission and unattended refusal. Reopen a plaintext project with the new-store choice without a native credential read, and check recovery debug output -> Passed on macOS. The elected owner refused an unattended first open with Unconfirmed and left no store or enrollment. Two fresh project choices used a single confirmed synthetic key. An existing plain project reopened with its original state and no enrollment. Argument and debug checks found no recovery text.
- [x] 1.2 @integration (agent) Attach during another client's session using correct and incorrect recovery, reject a changed identity or plaintext project and keep the original owner usable -> Passed on macOS. The recovered owner admitted a second matching client and served it after the first closed. Wrong keys failed for both writable and inspection attachment, a checked mismatched instance returned Changed, and the active plaintext target refused explicit recovery.

## 2. Owner handoff [critical]

- [x] 2.1 @integration (agent) Start the bundled owner in a fresh directory with a synthetic recovery key. Exercise incomplete input, departure, cancellation and normal attachment with no secret in arguments or diagnostics -> Passed on macOS with isolated keys and bundled Dolt. A fresh restore opened without a local marker and exposed the retained value to a surviving client. A child whose writer closed before delivery exited without publishing any endpoint. Truncated and invalid frames failed, and the existing native empty-owner and handoff cases passed. The closed fixture byte scan found no recovery key.
- [x] 2.2 @integration (agent) Check typed refusal while elected, stale tags, absent or malformed diagnostics and normal readiness behavior -> Passed on macOS. The private diagnostic retained each typed refusal only for the original starter. Another tag, malformed bytes and an oversized record supplied no refusal. Existing startup progress, failed retirement and concurrent cold election checks passed.

## 3. Engineering checks

- [x] 3.1 @regression (agent) Run focused memory tests, lints, type checks, formatting, repository checks, docs and Cospec validation -> Passed on macOS. All 21 focused memory tests passed using the bundled engine and isolated synthetic keys. Host and Windows-target Clippy, type checking, repository invariants, formatting, docs build and links, managed drift and strict Cospec validation passed. Native Linux and Windows execution and workspace coverage remain CI work. No actual user credentials or live provider were used.
