# Verification

## 1. Pinned installation [critical]

- [x] 1.1 @integration (agent) Check the official macOS arm64 binary, installation flags and locked tools -> The 2027.1.1 macOS arm64 archive matched upstream SHA-256 `8a03df461e6a39b716d9e87dd1dd82b4de5b1d4ae4cc74e161cee7195be6211b`. Checked CLI defaults and all 38 workflow installations across eight workflows. `mise install --locked` succeeded and neither the mise nor npm locks changed.
- [x] 1.2 @regression (agent) Check automation and documentation -> All 556 delivery tests passed. Host and Windows-target delivery lint, tooling lint, `docs:check`, `format:check`, `cospec:managed:check` and `//apps/kuru-tui:build` passed using 2027.1.1.
- [x] 1.3 @e2e (agent) Run the forwarded interactive task in a Unix terminal -> On a fresh Unix PTY the default and inner-only interactive probes both lost their terminal on 2027.1.1. Setting `interactive = true` on both tasks passed the stdin, stdout and stderr checks on 2026.9.13 and 2027.1.1. The real root `mise run run` task on 2027.1.1 opened an isolated offline demo in a 124×38 PTY, accepted and erased a draft and exited via `/quit` with status 0.

## 2. GitHub Actions

- [~] 2.1 @runtime (agent) Read the proposed merge on the Ubuntu GitHub Actions runner -> defer: Inspect the proposed merge installation and required jobs after pushing the branch.
