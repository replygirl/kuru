# Verification

## 1. Windows replacement [critical]

- [ ] 1.1 @regression (agent) Run the large-image recovery test that failed before old_moved in Arm64 job 165184004266 -> the real interruption, recovery, limit rejections and subsequent installation pass
- [ ] 1.2 @integration (agent) Hold a real reader denying delete sharing and release it while the original move waits -> the source stays put while blocked and moves once after the reader closes
- [ ] 1.3 @integration (agent) Keep a blocker, attempt another incompatible open under reservation and change evidence while waiting -> a persistent conflict fails before rename, the reservation excludes a late conflicting reader and changed evidence is rejected
- [ ] 1.4 @integration (agent) Run native delivery and platform checks on both Windows architectures -> checked publication, interrupted updates, installation and recovery stay green

## 2. Repository checks

- [x] 2.1 @integration (agent) Run host tests, Windows-target lint, formatting, repository checks, installation guide build and strict validation -> macOS passed 194 platform and 565 delivery tests. The four opt-in Homebrew, npm, pnpm and previous-release tests require separate tools or release inputs and were excluded from the ordinary suite. Both host lint tasks, both Windows x64 lint tasks, platform Windows Arm64 lint, format:code, docs:check (six content tests), lint:tooling, cospec:validate, strict change validation and cospec:managed:check passed.
