# Design

## Context

Some core constructors validate a value, discard it and then unwrap it later. Others check fixed internal defaults through the same visible assertions. Distinguish outside input from built-in data without altering the resulting configuration or policy.

## Goals / Non-Goals

Carry evidence from validation through use. Type and preserve existing source and ownership rules, including model effort discovery. No new user choices, policy revisions, schemas, mode changes or runtime wrappers.

## Decisions

- Keep the selected row or matched value in the existing control flow. Repeating a lookup offers no stronger proof and introduces another possible failure.
- Handle externally supplied invalid data through existing errors. A synthesized default could silently widen an automatic source or invent a model fact.
- Limit exceptions to an exact expression with an invariant that the built-in fixtures verify. Replacing fixed code with a fallible API at every caller would add unused branches and change public types.
- Start with origin and catalog handling, then inspect policy construction and all outside indices. Compare the same inputs and registered mode goldens before and after.

## Risks / Trade-offs

- [Wording drift] → Run every retained mode version and declaration check. Do not bless changed outputs.
- [Lost provenance] → Verify existing source and malformed-configuration cases, including denied or empty input.

## Seam ownership

The core configuration snapshot owns effective leaves, source claims and authority projection. The model catalog owns enrichment. A mode profile still owns effective policy and version material. No mutable runtime state changes owners.
