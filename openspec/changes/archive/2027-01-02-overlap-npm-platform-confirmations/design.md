# Design

## Context

Each platform has a separate npm name and history. Waiting for every
public replica to expose one version before sending the next makes five
delays add up. The launcher is the point where installers start selecting
these packages together.

## Decisions

1. Keep a single publisher and a fixed sequence. After every upload read
   all six registrations and validate the existing records, including all
   earlier confirmations. Only a successful npm exit allows an absent
   platform to remain pending while the next upload starts.
2. For an ambiguous exit, stop writing and check all records on the short
   schedule. Continue only after observing that exact version. Earlier
   acknowledged platforms still need to become visible. Never retry a
   write within the run.
3. Once all platform uploads finish, probe only outstanding records with
   one shared ten-minute wait budget. A positive probe removes redundant
   polls. Require fresh full evidence before downloading and again after
   all five tarballs match. Give the launcher its own confirmation and
   download windows. Skip any matching version already visible on retry.
4. Replay the five recorded waiting times with a simulated clock and
   real loopback downloads. A synthetic measurement isolates scheduled
   waits from upload time, runner load and npm replication variance.

## Risks / Trade-offs

A stopped job can leave several acknowledged but invisible platform
versions. Operators must allow propagation and check the public records
before rerunning the failed job. An incomplete set cannot advance the
launcher. A conflicting, unavailable or regressing inventory halts the run.
Registry operations remain independent and cannot form one atomic write.

## Operational surface

Only the existing hosted Release npm job uses this path. The plan job
retains read-only preflight. No workflow, environment, credential, runner,
tool version or package installation changes. The isolated server binds
only to loopback and uses synthetic identities.

## Integration contract

The pinned npm client returns a success acknowledgement or a sanitized
cause. The anonymous npm registry record must match the exact name,
version, latest tag, integrity and canonical tarball URL. All downloads
retain length and SHA-512 checks. Exercise the real client against a
loopback issuer and registry with independent public visibility deadlines,
a rejected request and a lost response.
