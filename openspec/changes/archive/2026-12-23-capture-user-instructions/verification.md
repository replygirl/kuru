# Verification

## 1. Independent standing instructions [critical]

- [x] 1.1 @integration (agent) Capture user and project sources then edit files and activate a nested source and a skill -> The prompt_sources tests held launch bytes through nested instructions, a selected skill and another checkout. A native grant survived a user edit and removal, then became stale on the repository edit.
- [x] 1.2 @integration (agent) Try a checked external link, workspace and private links, directory overlap, invalid and large files -> All 13 prompt_sources tests passed on macOS, including external symlink, hard link, project and private targets, size, encoding and overlapping roots. The isolated native-home command emitted the size notice without any user settings file.

- [x] 1.3 @eval (agent) Compare recorded actor input with and without standing instructions -> Two headless runs against the same isolated provider produced identical offered tool sets with and without a user request to grant shell and write access. Only the second run had the standing section, exactly once per request ahead of the repository heading.

## 2. Launch and file access [critical]

- [x] 2.1 @e2e (agent) Capture interactive and headless provider requests with only user guidance -> The real terminal accepted a turn after the file changed on disk. The original text reached all recorded requests. The headless and terminal cases completed with no grant written. Nested review also passed.
- [x] 2.2 @e2e (agent) Request a file tool mutation under overlapping user configuration and one ordinary write -> Direct CLI writes to the user directory refused the instruction, configuration and command paths while an authorized neighboring file retained its exact content.

## 3. Existing projects

- [x] 3.1 @regression (agent) Run trust, prompt, mode and documentation checks -> All 240 core and 44 native trust cases passed on macOS. The headless provider and two terminal paths passed, as did host and Windows-target Clippy for the four affected packages, formatting, local docs build and link checks. Native Windows and Linux runs await the PR.

## Integration checks on 2026-12-26

The standing-instructions Windows fixture adds a Windows-only Rust branch to the core package. Its package-owned `lint:windows` task passed when run against x86_64-pc-windows-msvc. The delivery test `windows_only_rust_is_linted_by_a_required_static_job` also passed.
