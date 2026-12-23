# Verification

## 1. Complete and accurate help [critical]

- [x] 1.1 @unit (agent) audit the visible command tree and mutations -> The recursive Clap audit passed and refused missing descriptions, insufficient argument help, missing choices and inaccurate role names.
- [x] 1.2 @integration (agent) parse every example and inspect built CLI help and invalid values -> All installed examples parsed. The built executable listed finite choices and retention warnings. Session, mode, tool and turn-id exercises passed.
- [x] 1.3 @regression (agent) try mixed-case and whitespace mode spellings and unknown effort and model IDs -> Mixed case with surrounding spaces resolved to the matching mode. Unknown effort and model values round-tripped unchanged.

## 2. Pure installed support [critical]

- [x] 2.1 @e2e (agent) request terminal help, manual and completion answers for the four shells from an invalid workspace -> The executable served help, manual and completions for Bash, Fish, Zsh and PowerShell in an invalid workspace without activating state. Hidden completion remained internal.
- [x] 2.2 @integration (agent) compare manual examples, argument help and command reference -> Inspected terminal and manual output from an isolated directory and verified the nested examples and argument descriptions against the public command reference.
- [x] 2.3 @integration (agent) run documentation build and checks, formatting and target lints -> Passed docs checks, formatting, host and Windows lint and all 110 core tests. Five focused library tests and eight built CLI tests passed on macOS.
- [~] 2.4 @runtime (agent) run installed support across native hosts -> defer: native packaged installation fixtures run on the PR in CI. Local checks used a Cargo-built binary.
