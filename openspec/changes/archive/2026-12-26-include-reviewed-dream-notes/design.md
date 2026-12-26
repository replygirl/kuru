# Design

## Context

An ordinary reflection can acquire an episode mark as soon as the owner has attributable history. The old query excluded every row with a mark. An encrypted mark can only be classified after the checked read.

## Goals / Non-Goals

Include explicitly selected, eligible wording. Keep personal notes, item-marked records, digests, covered originals and source references private. No permission or format changes.

## Decisions

Retain the exact revision, sequence, owner, origin, role and coverage predicates. Decode the bounded mark on the storage side and discard its metadata for a share. Exclude digests there before returning a row. Keep the facade's strict check on the resulting projection.

## Risks / Trade-offs

A damaged mark must prevent publication. Exercise a genuine episode with attributable history and verify exported text and omitted private metadata. Existing digest and covered-source refusals must remain intact.

## Operational surface

Use the existing session share preview and confirmation with one explicit note sequence. The UI still refuses unavailable notes without publishing a partial file.
