# Design

## Context

Kuru captures project and user contributions before starting a session. Command, skill, theme and mode validation already have separate owners. Installing an extension must not mutate those user files, grant permissions or add work to actor loops.

## Goals / Non-Goals

Add one explicit user review per install or update, a stable digest over all contributions and bounded discovery. Preserve project trust and user settings. This increment excludes subprocess contributions, downloads, workspace package requests and registry services.

## Decisions

- Use one UTF-8 TOML manifest containing named document text. An extracted executable tree would require a second update protocol and invite unreviewed sibling files. Archives can supply exactly the same document later.
- Keep installed documents with source, digest and enabled state in a bounded, privately published file outside the workspace. Independently copying to four live directories would permit partial installs. An explicit update reads the source again. Ordinary startup only reads the installed copy and checks the digest before interpreting contributions.
- Reuse native validators and catalogs. Preserve direct project and user precedence, and reject duplicate package contributions. Retain reviewed skill content for deferred selection so a later file edit cannot substitute prompt material.
- Offer the complete inventory and authority before any write, with an exact digest for unattended approval. A general confirmation switch would authorize content that changed between inspection and installation.
- Use the existing checked directory and atomic replacement boundary. Recheck the selected prior entry while holding the write lock. Never hold a lock across review.

## Operational surface

Use the existing native binary and its private user configuration directory. The package operation accepts a local file or directory and an interactive decision or exact digest. It requires no credentials, remote source, listening socket, database, container or new platform dependency.

## Integration contract

The application owns command parsing and review. The core package validates the versioned document, binds its original UTF-8 bytes to a digest and exposes enabled declarations through the ordinary configuration and prompt layers. The field-notes fixture exercises the installed catalog through the real executable. The checked user store keys proposals by package name and binds updates to the prior entry.

## Risks / Trade-offs

- Startup work → bound count, stored bytes and parsed inventories. Avoid discovery on fixed account paths and skip absent stores.
- Source drift → display inactive or changed entries, use a fresh review to update them and keep the last accepted state when a proposal is declined.
- Untrusted markup → bound and escape display, separate text selection from tool permissions, and never evaluate package text at install.
