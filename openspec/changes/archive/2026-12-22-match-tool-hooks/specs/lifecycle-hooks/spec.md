# Spec Delta

## ADDED Requirements

### Requirement: Tool hooks match the immutable proposed tool

Before launching a pre-tool or post-tool command Kuru SHALL match its optional
`matcher` against the tool's identity. A pattern without an alias matches
non-MCP tool names, including cognitive and dream calls. An alias selects only
tools from that exact configured MCP server, matching the original name from
the offered catalog. The case-sensitive whole-name glob supports `*` for
zero or more characters and `?` for one. Omitting the matcher SHALL select
every call reaching that event. An unmatched hook MUST spend no process,
execution or annotation budget and leave no hook observation. Selected
hooks retain their configured indexes, order, suppression and decision rules.

For MCP calls the version 1 request MUST carry the MCP permission selector
in a top-level `mcp` field independent of the existing payload. Argument
rewrites MUST preserve the exact proposed name and cannot change hook
selection, the MCP identity, or the final permission checks.

#### Scenario: First matching command is second in the list

- **WHEN** a read runs under a one-invocation budget with a write-only hook first and a read hook second
- **THEN** only the read hook starts and Kuru records its original index

#### Scenario: Two MCP servers advertise the same tool

- **WHEN** a pre-tool matcher denies a glob on one alias and an allowed call to the same original name targets another alias
- **THEN** only the first call is denied, and the hook sees its resolved alias and original tool alongside the unchanged payload name

#### Scenario: Parallel post hooks keep their own selection

- **WHEN** two parallel reads settle and only one matches a post-tool entry
- **THEN** only the selected result reaches that command, and both calls retain their receipts and order

#### Scenario: Existing and suppressed hooks

- **WHEN** a chain contains an unfiltered hook and a matcher for an unrelated tool below an owned hook launch
- **THEN** only the unfiltered hook is reported as suppressed and no command launches
