# Design

## Context

The owner already keeps one authenticated private Dolt store below the checked marker. Project remap is deliberate portability between workspaces. A person is selected independently by the private marker.

## Goals / Non-Goals

Give a person independent control of their records without a model, project approval or an active session. Keep every current project command compatible. Conversation policy, default prompts, provider approval and multi-store dreams remain separate work.

## Decisions

- Dispatch the explicit personal selector after retaining the workspace and excluded private data directory, before loading workspace settings. Depending on workspace startup would let broken project settings obstruct account-free removal. Reject combinations that could address project-only content. Resolve notes by exact mode and owner or declared store name.
- Pass the retained personal identity through dedicated maintenance methods. Bind existing opens to the inspected instance, check scope and marker on both sides of service access, and reuse the existing active snapshot, backup, verification, staging and purge implementations. A separate storage backend would duplicate recovery and ownership logic.
- Preserve project backup source bytes and exact canonical path validation. Personal images use the canonical personal scope bytes for their locator. Validate the history, storage, source and SQL origin together. Only matching personal identities can exchange data. Using the workspace path would tie an identity to one project and prevent directory recovery. Restore mints a fresh live instance and retains the recorded SQL origin.
- Keep the marker after explicit purge. Reuse recorded target identities, lease barriers and publication proofs. Check both original and restored activations before destructive work. Deleting the marker would also prevent recovery of the person's own backup.

## Integration contract

The selector chooses exactly one checked identity in one data directory. The private operation allowlist admits scoped status, bounded history and messages, exact note deletion, export pages and an owner-served native backup. Existing receipt, attachment, owner election, cancellation, checked publication and target absence rules still apply. Offline restore and purge require the existing maintenance barrier. Neither side can remap a personal image. There is no new wire shape or schema.

## Operational surface

`kuru memory --personal` selects personal maintenance. Inspection and export are read-only. Forget targets an exact active row and preserves older revisions. Backup and verify keep the full immutable dataset. Restore accepts only an absent matching store. `purge --yes` removes that store's retained trees and keeps its marker. Diagnostics name the selected scope and exclusions separately from structured output. Standard project purge points to the independent personal command.

## Risks / Trade-offs

- Legacy backups encode the source as path bytes. Typed locator validation preserves prior project acceptance while requiring an exact personal scope even after relocation.
- An open or stale client may race a purge or restore. The inspected instance guards existing opens. Checked owner maintenance and retained target identities protect directory changes.
- Independent images contain private data. Documentation names the marker needed for recovery and the explicit removal limits. Existing bounded export and native publication keep staged output private.
