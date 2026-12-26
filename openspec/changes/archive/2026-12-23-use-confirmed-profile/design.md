# Design

## Context

IFS parts already have project notes. A distinct profile grant activates only for an eligible part when the person has enabled access here and the checked destination still matches. The runtime currently uses the same broad test for personal access and for withholding current note companions. Adding just the profile permission can therefore erase an ordinary project note's companion answer.

## Goals / Non-Goals

- Share confirmed preferences on equal terms. Leave pending or unconfirmed records outside prompts.
- Keep the scope of each memory action observable and narrow.
- Preserve defaults on omitted declarations, private project histories, actor isolation and existing authorization.
- No new setting, permission prompt, destination, storage migration, command or transport.

## Decisions

Use the existing declarative active audience with confirmed reads and proposals. An empty writer set requires human action to publish any suggestion. Hardcoding the seed IDs would exclude newly admitted parts. The audience still excludes relationships, inactive identities, silent units, other principals and unrelated sessions. The runtime enforces the current recipient and local choice on every authorized read or action. A standalone dream cannot read a profile. If the mode keeps all notes and stores in the project it only needs to reconcile prior effects. Acquiring a personal database just to discard it would add startup work and an unnecessary permission lookup.

Distinguish a grant for personal notes or stores from general access. Withhold call arguments for explicit or ambiguous non-project scopes, classified or carried items and sensitive grants. A private memory call in a batch with a local note also withholds that note's arguments from the call transcript. Retain the unmodified calls for normal tool authorization. Checking only the personal switch would leak attempted writes on a disabled route. Keep the conservative projection on replay, context rebuild and compaction since those rows lack grant evidence.

## Operational surface

In a project where personal memory is enabled, open `/personal profile`, inspect the source and current wording, then confirm or cancel. A private permission elsewhere gives no authority here. Turning access off withholds personal evidence and tools. Existing project notes remain local.

## Risks / Trade-offs

Project-only permissions must not make personal text durable as a companion. Verify a batch with two kinds of memory, direct private arguments, stored and reconstructed context and an independent project. The new profile declaration intentionally changes the inspection fingerprint and future eligible requests. It leaves completed answers untouched.

## Migration Plan

The mode declaration updates at the ordinary preparation boundary. The reference profile remains available to compare the previous behavior. Removing the declaration withholds profile access without editing personal records.
