# Tasks

## 1. Scope evaluation dispatch in the project policies

- [x] 1.1 Grant only the two named evaluation commands on the fixed repository and main ref, with all services for the permission comparison. The Codex policy checker compared 62 cases against the previous policy using both project files. Of those, only the two grants changed from unmatched to allowed. All 19 previously forbidden cases stayed forbidden. Other workflows, repositories, branches, services and extra flags before the workflow selector received no grant.
- [x] 1.2 Add the same two literal commands to Claude Code and OpenCode. Claude Code’s published settings schema and OpenCode’s v2 schema passed. Comparing both files with Codex’s command tokens confirmed two identical literal grants. All 53 existing Claude Code entries stayed intact.
- [x] 1.3 Document the grants, the separate spending approval and policy loading. The docs build, artifact and link checks, tooling lint and Cospec managed-file check passed. No paid dispatch or live policy reload was part of verification. The archive commit follows this one.
