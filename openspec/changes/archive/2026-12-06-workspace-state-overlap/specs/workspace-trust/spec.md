## MODIFIED Requirements

### Requirement: Exact-root private approval state

Kuru SHALL bind persistent workspace approval to the normalized canonical root
path, current native directory identity, complete manifest schema and digest,
and sorted claim digests. The complete manifest digest MUST also bind every
contributing automatic configuration or instruction source's full path identity
through an unambiguous private encoding or digest, never its truncated display
label. Authority-neutral configuration edits at the same source path MUST NOT
invalidate approval. Adding, removing, reordering, changing or replacing an
automatic instruction source MUST invalidate approval. Only an explicit `trust
approve` action or the full-manifest persistent TUI choice MAY create or update
persistent approval; the stored claim digests are audit data and MUST NOT act as
partial grants. A matching complete approval MAY satisfy a command's applicable
claim subset, but any authority addition, removal or value change MUST
invalidate the entire stored approval. Approval state MUST be checked, private,
bounded, strict-schema and atomically updated in the private data directory
separate from Dolt. Native file tools and automatic workspace configuration and
prompt capture MUST exclude the private data directory. Approval state MUST NOT
retain raw configuration values, instruction contents or redacted display strings. Approvals MUST NOT inherit to parent or child roots. Invalid, unsafe,
replaced, oversized, linked or uncertain approval state MUST fail closed before
authority activation.

#### Scenario: Changed authority or root identity
- **WHEN** an authority claim changes, the normalized root changes, or the root
  object at the same path is replaced
- **THEN** the stored approval does not match and activation requires a new
  explicit approval.

#### Scenario: Changed instruction source
- **WHEN** an automatic instruction source is added, removed, reordered,
  replaced or changed after approval
- **THEN** the complete stored approval is stale even if all configuration
  authority is unchanged.

#### Scenario: Authority-neutral configuration change
- **WHEN** only an ordinary setting changes while the exact root identity and
  canonical authority manifest remain unchanged
- **THEN** the matching approval remains valid.

#### Scenario: Subset command after approval
- **WHEN** a complete current-manifest approval matches and a command needs only
  a subset of its claims
- **THEN** that command may use its subset without creating a narrower record
  or treating individual claim digests as grants.

#### Scenario: Private state beneath the workspace
- **WHEN** the workspace contains private Kuru data, including a path that could otherwise supply an automatic configuration or prompt source
- **THEN** Kuru omits the private data path from native file operations and automatic source capture. Persistent approval remains bound to the selected workspace.
