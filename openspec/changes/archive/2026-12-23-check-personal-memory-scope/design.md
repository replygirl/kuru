# Design

## Context

A canonical project can already have many worktrees, drivers and readers. None identifies a person. A provider can sign out or change accounts while the private Kuru data directory stays the same. Personal scope needs a stable local address before any additional owner can be opened.

## Goals / Non-Goals

- Check two distinct canonical scope kinds and validate owner-specific note and named-store addresses. Keep session, transcript, topology and state addresses project-only.
- Create and inspect the data directory's marker without requiring project configuration, provider authority, SQL or a terminal.
- Leave store ownership, lifecycle commands, project choices, mode grants and actor assembly to follow-on changes. Existing prompts and built-in policy stay unchanged.

## Decisions

- Personal note and named-store addresses bind the mode and declared owner or store name independently of a project's physical layout. Two projects may use different layouts at once. A project layout migration cannot rename another scope's records.

- Use the canonical project prefix and digest unchanged. Give personal scopes their own prefix and a digest derived from a random identifier with an explicit domain. Hashing the data directory path would silently change the identity when moving a backup. Include the derived digest in the versioned marker for consistency checks.
- Keep a checked, owner-private personal root beside the existing project inventory. Inspect the marker and the root for evidence of earlier use. Publish a complete private root in one exclusive move on first use. Creating a replacement directly under a populated directory could bind the wrong store. A missing or unreadable record cannot authorize a replacement in a populated root.
- Serialize first creation with a stable lock in the retained data directory. Independent replacements would let two starters observe different identities. Revalidate the root and bind the exact marker on every admission. Keep filesystem enumeration and publication on awaited blocking workers.
- A single generic failure would hide the recovery action. Distinguish absence, ambiguity, damaged input and a disagreement with an existing store or expected scope. Refuse before any storage or activation request.

## Integration contract

The memory package exposes read-only discovery and explicit initialization to trusted callers with a retained private data directory. Core scope and namespace checks give the next layer an exact scope to validate during service admission. Neither operation infers permission to send rows or create a database.

## Risks / Trade-offs

The identifier and private memory must be backed up together. A mixed copy or an interrupted first publication refuses until the operator restores consistent private state. Inspection has no fallback identity. The personal root contains its own control files so validating a marker has no dependency on the number of projects.
