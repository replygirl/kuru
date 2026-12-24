# Design

## Context

A private candidate inherits all live dream messages. Its name is derived from an unrecoverable creation UUID and a store instance. Existing inventory establishes the selected coordinates, while the log records proposals and omits provenance.

## Goals / Non-Goals

Keep the existing automatic validation and publication path and leave all action selection to later runtime work. Keep inspection detached from provider requests and writable capabilities.

## Decisions

- Extend serialized report rows with a private evidence field after staging. Existing report decoders ignore it. A second state table would duplicate ordered history and introduce another commit boundary.
- Bind evidence to the original checked creation and the last pre-report revision. Validate the final commit parent through existing immutable Dolt queries, including bounded checked private merges. Trusting only a branch name lets a newly created branch inherit another dream's evidence.
- Use the existing logical message pager for live records. Return typed allowlisted descriptions. Forwarding raw validation strings could disclose hook output, private provider diagnostics and proposed instructions.

## Risks / Trade-offs

- A previous client may have written a valid report with no creation evidence. Keep that history readable and withhold action eligibility.
- A branch may change between inspection and a later decision. The read result is descriptive only. Any future decision has to repeat the exact lookup under dream ownership.
