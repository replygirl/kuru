# Design

## Context

The existing manifest already identifies the Dolt version, source commit, upstream URLs, sizes and digests. A refresh is the point at which those values are still under review.

## Goals / Non-Goals

Scope this evidence to public Dolt release assets and GitHub artifact attestations. Keep downstream release attestations and the built-engine reproducibility check independent. No new signing keys, automated pin rewrites, new CI job or runtime network calls.

## Decisions

- Add one memory-owned maintainer task using the delivery package’s existing parser and checked file access. Read named archives from a supplied directory, keeping a failed proposal outside the prepared cache. Embedding network checks into ordinary preparation would prevent offline installation.
- Use GitHub CLI for the public release, source and organization digest lookups and its signature verifier. A failed verification alone does not establish absence. Require an unambiguous release and complete advertised results for the upstream repository, then insist on verified reports for all of them. Stop on unsupported detached signatures for a deliberate verifier review. Silently accepting unknown formats would understate the evidence available.
- Record a single receipt for the proposed refresh in its verification record. Keeping this transient evidence outside the manifest avoids migrating two independent production parsers or freezing verification results into a shipped artifact.

## Risks / Trade-offs

- [Incomplete public evidence] → Check GitHub’s release assets and public attestations, and require manual review of the upstream release notes and signing instructions. Block unsupported evidence until a suitable verifier has checked it.
- [Availability and conflicting data] → Refuse failed, oversized or ambiguous lookups. Maintainers can rerun the check against the same bytes. Existing builds do not depend on this service.

## Operational surface

Run the maintenance task once on a trusted checkout with the proposed manifest and a local directory containing all named upstream archives. A GitHub CLI with `api --paginate --slurp` and `attestation verify --source-digest` needs public release and attestation read access. Use sequential checked child commands with the existing execution and output limits. No listener, application token, provider key, write access or additional binary architecture requirements.

## Integration contract

The task compares the fixed public dolthub/dolt repository ID, v-prefixed release, resolved Git commit and exact expected asset inventory with the parsed manifest. Public digest queries return organization-level items filtered by numeric repository ID. A successful verified CLI report must identify each covered subject by filename and SHA-256. Read JSON only after successful exit. The isolated fixtures supply the same public metadata and verifier output shapes without using a live GitHub login.
