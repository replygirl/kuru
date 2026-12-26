# Verification

## 1. Preparation and embedding [critical]

- [x] 1.1 @integration (agent) Prepare and import the pinned public model and exercise refusal cases -> All 13 bundle preparation tests passed on macOS, including invalid pins, a missing offline model, a same-size substitution, import and reuse by file identity, and a second hard link. The pinned 29,889,227-byte input also passed the real package task.
- [x] 1.2 @integration (agent) Build using the prepared mirror and exercise the local verifier -> The app built from the offline mirror. Running the compiled build verifier against isolated directories refused a missing file, an equal-length all-zero file and a second hard link without writing speech.bin. The accepted output compared byte for byte with the pinned input.
- [x] 1.3 @e2e (agent) Run installed voice diagnostics and read licences without configuring an account -> The local voice check and license comparison passed on the ordinary macOS build and both installed copies. No microphone, speaker, user credential or paid service was used.

## 2. Delivery [critical]

- [x] 2.1 @e2e (agent) Install and update a packaged binary using isolated native fixtures -> All eight macOS embedded runtime tests passed. Direct installation and self-update both verified speech and persisted chat from an empty offline cache. The fixture measured 129,820,984 executable bytes under the unchanged 134,217,728-byte ceiling and an 85,541,019-byte archive.
- [x] 2.2 @regression (agent) Exercise workflow contracts, package checks, lint and docs -> Passed 31 repository cases, repository validation, 42 release workflow cases and the other local release contracts, code formatting, host and Windows-target Clippy, and the documentation build with local links. Native Windows and Linux execution and the combined line gate belong to hosted CI. No release or live device test ran.
