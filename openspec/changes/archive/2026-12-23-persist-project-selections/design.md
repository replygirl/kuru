# Design

## Context

The configuration stack has two layers at the workspace root separated by remembered choices. Authority originates from selected settings in the checked repository sources. Editing the flattened inspection output would leak higher layers into the file and discard comments.

## Goals / Non-Goals

Expose one planning and publication path usable by both the CLI and the interactive session. Keep memory, provider access, general configuration editing and trust decisions out of the shell command.

## Decisions

Use an explicit typed choice and the original value span in the target TOML. Insert a missing root field ahead of any table. Reparse the result, check merged constraints and reject invalid choices even under a higher override. Use boolean false to request default effort because every string can name a provider capability.

Retain the workspace and checked target while staging. Recheck the target before publishing a sibling with the existing access policy. Preserve the separate failure phases of checked publication. Git private exclusion runs only after successful creation, so an exclude failure has its own outcome.

## Risks / Trade-offs

A fresh launch can still pick a remembered preference. Surface that possibility for project writes without opening the store. Keep diagnostics free of neighboring TOML and credentials. Recheck name and content at publication. An independent writer ignoring advisory locks can still race the final filesystem operation.

## Operational surface

Local CLI and checked filesystem operations on all supported hosts. No server, credential lookup, new binary dependency or network request.

## Integration contract

Use the checked workspace and cleaned Git environment used by local discovery. Query tracking and ignore status for one literal path. Resolve the private exclude destination through repository metadata and escape the path prefix. A Git error cannot authorize a tracked local target or change a tracked ignore file.
