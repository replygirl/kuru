# Verification

## 1. Checkout version requirement [critical]

- [x] 1.1 @regression (agent) Run locked tool selection with mise 2026.9.13 and 2026.12.23 before and after the fix -> On macOS Arm64 both accepted the old root in a locked dry run. The older release then reported npm missing from both package locks. After the change both versions exited 1 in all three locations with “mise version 2027.1.1 is required” before selecting tools.
- [x] 1.2 @e2e (agent) Run `mise install --locked` at the root and install locked Node and npm for the docs app and delivery npm environment -> All three installs passed with mise 2027.1.1 on macOS Arm64, both in the worktree and with an empty tool cache using a copy of its mise files. Both packages selected Node 26.15.1 and npm 12.2.3. All five mise lockfile hashes matched the base commit.
- [x] 1.3 @integration (agent) Compare the root minimum to the version supplied to every `jdx/mise-action` step -> Parsed the workflow YAML and checked all 38 steps across eight files. Every version matched the root string `2027.1.1`.

## 2. Contributor instructions

- [x] 2.1 @integration (agent) Check the installation, development and dependency guides and run the repository documentation checks -> The three guides require 2027.1.1 and the current instructions contain no old minimum or soft pin. `mise run docs:check` passed lint, formatting, the site build, six example tests and the link and anchor checks.
