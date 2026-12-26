# memory-search Specification

## Purpose
People and parts can find decisions and other retained words beyond the current context window. The memory owner checks access before matching and again when reopening a source. One bounded read serves the command line, terminal and private actor tool.

## Requirements

### Requirement: Owner search over retained words

The memory owner SHALL search eligible content at one committed revision, independently of the recent context window. It MUST decode the authorized text before matching, use bounded working sets and leave no index or readable temporary copy. The operation MUST be read-only, cancellable and subject to the service's progress checks.

#### Scenario: An older row is still relevant

- **WHEN** a query matches a record outside the current history window, including one retained through a schema upgrade or restore
- **THEN** the owner returns the matching words and source without changing the stored message

#### Scenario: Typed content

- **WHEN** words appear in messages, notes, current summaries, episodes, digests or modeled state reports
- **THEN** search finds the actual wording, including punctuation and non-Latin text
- **AND** it excludes storage syntax, images, reasoning, provider state, tool arguments and private pending work
- **AND** tool result content requires explicit selection

#### Scenario: A record changes

- **WHEN** a note is forgotten, a candidate is promoted, or a change is undone
- **THEN** a new query reflects the resulting live records, never a staged candidate

#### Scenario: Text is sealed

- **WHEN** stored text has to be opened by the owner
- **THEN** the same authorized wording yields the same matches without writing that wording back to disk

#### Scenario: A client leaves during a scan

- **WHEN** the peer disconnects or progress delivery fails
- **THEN** the owner ends that read and leaves other sessions and their mutation receipts intact

### Requirement: Checked search pages and sources

Search SHALL return excerpts around matches, the kind and available actor, mode and session attribution. It MUST use a stable MessageId for message rows and the corresponding checked identity for each other source. It SHALL rank by relevance with newer ties first or accept an explicit newest or oldest order. Limit count and bytes and report truncation using only authorized records.

#### Scenario: The same message was stored more than once

- **WHEN** one conversation message is retained in separate streams
- **THEN** a project search by the person gives one occurrence with a source they can reopen

#### Scenario: A caller continues or reopens a result

- **WHEN** the store, scope, query, filters, order or pinned revision no longer match the continuation
- **THEN** the owner refuses it
- **AND** reopening a hit verifies current authority and the identity of the selected source before returning its text

#### Scenario: Many or no results

- **WHEN** a search finds more than a bounded page can show
- **THEN** it offers a checked continuation while another page is available and reports any further bound
- **AND** a query with no authorized matches returns an empty page without indicating that other rows exist

### Requirement: Human search in one store

The person SHALL be able to search a project from the terminal and command line, narrow by identity, session or kind, and open a result without starting a conversation. Explicit personal searches MUST stay distinct from project results and respect the selected identity. Search MUST NOT widen the user's permissions on a parent directory.

#### Scenario: Inspecting a decision

- **WHEN** the person selects a query, a matching record and then the matching source
- **THEN** the displayed source and origin correspond to the selected match, and no prompt or provider request is recorded

#### Scenario: Scope stays separate

- **WHEN** both stores have matching words
- **THEN** project search excludes the personal store
- **AND** a provider-free personal command reads only the selected person's records
