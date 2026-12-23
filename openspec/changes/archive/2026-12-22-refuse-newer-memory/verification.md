# Verification

## 1. Newer project refusal [critical]

- [x] 1.1 @regression (agent) commit the next project version then open it with the built CLI -> The built CLI first failed this regression with only “unsupported Dolt memory schema version 11”. After the change, memory status and run both exited unsuccessfully with newer_memory_schema, the affected schema, both versions and the upgrade advice for main and usage.
- [x] 1.2 @e2e (agent) compare the project before and after the built CLI refusal -> Fresh embedded-Dolt projects preserved the entire ordered branch name, revision and clean-working-state inventory after both refused requests.

## 2. Independent admission paths [critical]

- [x] 2.1 @integration (agent) try a newer usage branch and backup -> The real-image restore test passed for both registry versions one step ahead. It checked the typed condition, unchanged source inventory and absent target. It uses one detached checked session to measure all historical refs, including those before project identity was established.
- [x] 2.2 @integration (agent) attach to a newer service -> A native owner with a newer service record and matching handshake refused run, doctor and doctor --json before session dispatch. The JSON reported the stable condition, found/supported and upgrade_kuru.
- [x] 2.3 @regression (agent) check known, older and invalid schema paths -> 61 memory tests passed including migration, usage validation, historical dirty restore and older registry refusals (3 reading 4 and 8 reading 10). Two built CLI tests and six existing doctor cases passed with fake credentials and isolated stores on macOS.

## 3. Portability and documentation

- [x] 3.1 @integration (agent) check user documentation, lint and formatting -> Both affected packages passed host and Windows-target Clippy. Documentation build and content, formatting and diff checks passed.
- [~] 3.2 @integration (agent) run cross-version tests on all native platforms -> defer: the built CLI and real native image tests run on Linux and Windows through repository CI. Local execution was on macOS.
