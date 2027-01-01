# Tasks

## 1. Separate private test declarations from library exports

- [x] 1.1 Reproduce the false public caller on the real Git planning fixture with a private test method and a public method that share a name. Confirm the transitive test is selected before the correction.
- [x] 1.2 Update the workspace walk and verify the private-only diff stays local while mixed changes, configurations shared with production and changes to the declaration still reach consumers.
- [x] 1.3 Document the rule, replay the evaluation diff and run planning, filter and platform fixtures plus delivery lint, tooling, docs and formatting. The archive commit follows this one.

## Evidence

- Before the correction the private method edit also selected the terminal through runtime. Afterward only the owning package was selected. A public edit in the same diff, a changed declaration, a feature gate and two mutually exclusive declarations all retained the terminal.
- Replayed `81cfe9d86..2dbfa401c`. Previously the workspace walk picked 42 terminal, 70 connector, one memory and 515 runtime names. The corrected walk kept the memory source reader. The package walk still selected all 70 connector filters, including the four evaluation checks.
- The sorted workspace matches were identical before and after on the service restart, evaluation telemetry and editor changes. All three Git planning, filter and native coverage routing tests passed locally, as did delivery Clippy, tooling checks, documentation and formatting. Hosted checks run on the PR.
