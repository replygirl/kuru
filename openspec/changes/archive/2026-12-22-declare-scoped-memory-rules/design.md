# Design

## Context

The reader already names omitted choices. Store and rule validators operate on the resolved roster.

## Goals / Non-Goals

**Goals** include reproducible scope, withdrawal and development policies. **Non-Goals** include loading files or changing the storage schema.

## Decisions

Read the existing typed records under separate keys. Reuse roster and store validation in the profile and declaration paths to prevent inconsistent checks. Keep the reference proposal limit independent of custom plans and refuse conflicting explicit values. Store names can appear in a human inspection. Active defaults reveal only fixed key and policy names.

## Risks / Trade-offs

A plan could silently override a proposal limit. Compare explicit limits at preflight and verify the runtime keeps enforcing its hard cap. A missing grant could disclose a private source. Run a real-store turn through the declaration and check recipient-specific withdrawal and restoration.
