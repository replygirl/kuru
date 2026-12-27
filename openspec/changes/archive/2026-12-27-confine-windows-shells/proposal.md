# Proposal

## Why

Windows users can select a restricted profile, but every such shell call currently ends in a setup refusal. The earlier process security environment was absent on Windows Server and could expose private aliases and new protected names on Windows 11. A write grant on the project directory would have the same problem with new names.

## What Changes

- Start stock Windows PowerShell with a fresh low-privilege identity and the existing process owner. Keep command text back until Windows isolation, standard modules and the private command channel are ready.
- Keep direct project access closed. Give the initial shell a small set of ordinary PowerShell file commands backed by live operations on checked directories. Use the same path protections for the workspace, per-command temporary area and approved extra roots. Expose these limits in approval, tool descriptions and user documentation.
- Require independent control of networking, local listeners and private files. Refuse a request before sending the source if the host cannot supply the required boundary. Preserve the existing attended exception and managed locks.

## Capabilities

### New Capabilities

### Modified Capabilities

- `shell-confinement` — enforce the two opt-in profiles on supported Windows hosts and report the scope and any setup refusal.

## Impact

Changes the Windows process boundary in kuru-platform, the built-in shell in kuru-connectors, native fixtures, the command-line checks and the shell documentation. The unrestricted default, generic commands, hooks, MCP servers, profile settings and tool identities stay unchanged. No installer, driver, administrator service, project permission rewrite or repository copy is required.

## Surfaces

- [x] interactive — command-line output, approval and in-session profile reports
- [x] deploy — owned Windows child process and inherited communication handles
- [x] integration — Windows process, filesystem and stock PowerShell interfaces
- [x] agent-behavior — tool scope and bounded shell result evidence
