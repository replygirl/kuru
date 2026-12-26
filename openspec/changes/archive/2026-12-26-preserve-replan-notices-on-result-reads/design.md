# Design

## Context

A tool batch can activate reviewed nested instructions before its final call. Later calls receive a notice without executing. A result-page reader otherwise expects valid JSON from the retained tool result store.

## Goals / Non-Goals

Preserve the notice and turn continuation. Keep malformed executed pages as errors. Do not change the authorization or recovery policy.

## Decisions

Use one constant for the runtime's own instruction refresh notice. Only that exact output bypasses strict result parsing. Retain the usual projection and receipt path for skipped calls.

## Risks / Trade-offs

The actual page reader is the only producer of executed page JSON. Test the notice through batch dispatch as well as a corrupt page directly so that the exception cannot hide malformed output.
