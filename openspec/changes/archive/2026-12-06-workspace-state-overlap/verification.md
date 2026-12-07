# Verification

## 1. Uniform workspace launch [critical]

- [x] 1.1 @regression (agent) launch and resume a real isolated demo conversation from a workspace whose default data directory is beneath it -> previous startup fails, corrected startup and resume work from the same canonical workspace.
- [x] 1.2 @e2e (agent) launch with an explicit private data directory equal to or above the working directory -> memory remains usable and the native file view offers no private paths.

## 2. Private state remains private [critical]

- [x] 2.1 @integration (agent) exercise file tools against normal and excluded paths, including permission-approved prepared reads and checkpoint undo -> normal files work, private entries and content remain inaccessible.
- [x] 2.2 @integration (agent) exercise automatic config, instructions, relative imports and project prompt sources -> private source candidates are omitted before loading them; ordinary authority review remains in effect.
- [x] 2.3 @unit (agent) verify absent and replaced state boundaries with native directory fixtures -> planned protection holds before creation and ambiguous or changed identities fail closed.
- [x] 2.4 @eval (agent) inspect the model-facing catalog and results in a controlled session with workspace files and synthetic private data -> private entries are unavailable even after ordinary tool approval, while workspace files remain usable.

## 3. Repository verification

- [x] 3.1 @integration (agent) run focused package tests and repository checks -> affected suites pass, with unchanged native CI and coverage gates.

Observed on macOS arm64:

- The previous packaged CLI returned the outside-workspace error with
  `XDG_DATA_HOME` set to the isolated working directory. The revised CLI passed
  the conversation and resume regression, including a separate durable scope
  from the data directory itself, an ordinary sibling read, a denied private
  read, a filtered listing and an empty native file catalog inside private state.
- Focused connector tests passed for scoped listing, grep, glob, prepared reads,
  writes, deletion, checkpoint undo, and link rejection. The configuration suites
  passed, including private config, prompt commands, skills, imported
  instructions and skill references. Platform coverage passed at 95.20%.
- CLI, doctor, preferences, and trust suites passed. The native auth status test
  now covers contained data and verifies that status creates no state. Host and
  Windows lint, and the public docs build and content checks, passed.
- The full local TUI task also exercised unrelated acceptance targets. Its
  packaging fixture refused the full-debug executable at its existing input
  bound. The PR still requires native packaged acceptance and combined
  coverage through the existing CI gates.
