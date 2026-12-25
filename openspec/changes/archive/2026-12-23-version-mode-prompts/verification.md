# Verification

## 1. Independent versions [critical]

- [x] 1.1 @integration (agent) resolve declarations with changed wording, settings, models, effort, optional label and dream plan -> Both mode_versions integration tests passed. All four built-ins round-tripped. Omitting any resolved declaration changed its profile digest with a fixed common digest. Mutating seed text, relationship instruction, direct contact, dream wording, model and effort under one label preserved authored IDs and yielded distinct digests. Invalid labels were refused.
- [x] 1.2 @regression (agent) exercise compiled decisions and a changed golden -> The guard failed against an empty revision map. With the twelve observed policy digests installed it passed, including the changed speaker decision under otherwise identical inputs. All 151 core tests and core Clippy passed.

## 2. Request fidelity [critical]

- [x] 2.1 @eval (agent) compare built-in seed hashes and provider request goldens -> The unchanged four-mode SHA-256 seed pins and all 151 core tests passed. Runtime fixtures verified request prefix boundaries, actor identities, current selection, direct messaging, consultation through relationships, dream requests and private isolation in all four modes. Compaction kept its separate tool-free request contract.
- [x] 2.2 @runtime (agent) compare project text and shared prompt variants -> All eight focused runtime tests passed on macOS. Two managed projects sent distinct Unicode instructions before the shared prefix boundary. Every captured request omitted both digest values and both profiles reported identical digests. Altering each of the 15 compiled template inputs in turn changed only the common digest.

## 3. Delivery

- [x] 3.1 @regression (agent) check documentation, static checks and archived contracts -> Core and runtime Clippy on macOS and runtime Windows-target Clippy passed. Formatting, docs build, artifact and link checks, git diff and strict change validation passed. Native Linux, Windows and workspace coverage remain for CI.
