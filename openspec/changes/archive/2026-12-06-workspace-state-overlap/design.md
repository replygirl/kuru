# Design

## Context

The retained workspace identifies the session and its file authority. The data
directory identifies Kuru's own storage. Physical containment between the two
does not have to imply any authority to read or change private files.

## Decisions

- Keep the configured working directory and its identity. Apply one private
  data exclusion to checked paths before workspace sources or file tools use
  them. When the workspace itself is excluded, every workspace file target
  falls under the same rule and normal conversation can still open.
- Capture the private directory or its nearest existing ancestor with native
  no-follow checks. Reserve the intended name while missing and retain the
  actual directory identity when created. Revalidate the boundary and target
  before opening files, descending into directories, publishing mutations or
  using a previously approved path.
- Workspace source discovery, including relative instruction imports, project
  skills and their references, shares the exclusion. Explicit user configuration
  and Kuru's internal state use their own existing checked access. Persisted
  approvals and grants keep their workspace and manifest binding.
- File listing and search omit excluded entries before traversing them. File
  reads and mutations, including prepared reads and checkpoint undo, enforce
  the same boundary regardless of permission decisions.

## Operational surface

Local CLI and TUI startup on all supported platforms. No network or deployment
configuration changes.

## Risks / Trade-offs

- Native identity resolves existing aliases. A replaced or uncheckable
  boundary fails closed for filesystem and authority-source access.
- Approved local shell, stdio MCP and hooks still have the privileges of the
  local user. This design governs Kuru's own filesystem access.
