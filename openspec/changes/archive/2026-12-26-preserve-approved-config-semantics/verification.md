# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Parse an escaped repository command and an unescaped reference with no environment lookup -> The escaped repository command failed before the change. The fixed parser kept the literal shell expression, rejected an unescaped environment reference and made no environment lookup in this fixture. The credential-reference CLI case also passed.
- [x] 1.2 @regression (agent) Edit an unrelated field with referenced and constrained settings, then change catalog selection under a provider-default lock -> All 26 targeted core checks passed after five initial failures. These included inactive and active constraints, managed provider-default effort during discovery, explicit mismatches and unrelated edits.
- [x] 1.3 @integration (agent) Load linked and unusable user roots and exercise protected tool paths -> The macOS filesystem fixtures passed with independent user guidance behind a link, rejection of a repository-controlled link and no loss of unrelated tools when the user directory was unusable.
- [x] 1.4 @e2e (agent) Exercise command-scoped aliases, unknown agents and unavailable engine paths -> All eight CLI trust cases passed. A new owner now reports the missing engine’s error kind without the path, then starts with the verified engine. The alias and language fixtures exposed only the selected setting. All-target host Clippy and documentation checks passed.
