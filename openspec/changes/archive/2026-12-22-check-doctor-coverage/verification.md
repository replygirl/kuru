# Verification

## 1. Fixed result vocabulary [critical]

- [x] 1.1 @equivalence (agent) run the existing native doctor integration suite and newer service check unchanged -> All eight unmodified doctor integration tests passed. The built CLI also preserved the newer running service refusal and version evidence.
- [x] 1.2 @regression (agent) remove individual entries from an in-memory copy of the guide -> The guide covered every serialized condition and each of the four numeric codes. Deleting each entry individually made the check reject its copy.
- [x] 1.3 @integration (agent) run formatting, lint, docs and strict checks -> Formatting, host and Windows-target Clippy, documentation build, content, local link and anchor checks and strict validation passed.
- [x] 1.4 @e2e (agent) run the built doctor with and without JSON in the same fresh project -> With an empty project and isolated synthetic home, doctor and doctor --json both reported the missing subscription sign-in and exited 3. No data directory was created.
