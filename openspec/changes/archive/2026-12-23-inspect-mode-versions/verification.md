# Verification

## 1. Checked evidence [critical]

- [x] 1.1 @integration (agent) inspect real part, relationship, runtime, old and storage-only records -> A bundled-engine state revision attributed two part IDs, a coincident relationship ID and the runtime. The historical projection returned the one verified instruction after a later membership change, deduplicated repeated contributions, omitted unrelated text, unit receipt metadata and raw state, and kept legacy and storage-only sources distinct.
- [x] 1.2 @runtime (agent) check unavailable, ambiguous and mismatching instructions -> The same fixture verified duplicate and absent membership, a mismatched digest and a relationship with matching part ID and digest. Each retained its writer with an explicit unavailable explanation. Malformed membership returned an error without echoing its private value.

## 2. Operator controls [critical]

- [x] 2.1 @e2e (agent) invoke history, revision and wording commands against isolated bundled memory and exercise invalid inputs -> Real CLI checks on macOS compared the exact revision and session listing before and after inspection. Ambiguous options, an invalid hash and missing stores refused without provisioning. With the Responses API key explicitly empty, an older Jungian pool reported only its changed ID, retained its head and acquired no new session.
- [x] 2.2 @e2e (agent) drive the real TUI through the mode picker and revision inspection -> The native macOS PTY showed both actual short digests in the 80×24 picker and the selected hash and matching profile in a 120×36 history report. An adjacent pool inspection flow also passed. Reviewed rendered snapshots of all four built-ins at 46×18 and 140×50. A labelled test definition kept its canonical selection, with no label on the ordinary screen.
- [x] 2.3 @regression (agent) check static quality, docs, native fixtures and CoSpec -> All selected checks passed on macOS including the real historical projection, two CLI scenarios and two PTY flows. Workspace formatting, host and Windows-target lint for kuru and kuru-runtime, both typechecks and the public docs build and link checks passed. Native Windows and Linux execution and workspace coverage remain with CI. No live accounts were used.
