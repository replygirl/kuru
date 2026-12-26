# Design

## Context

An installed server can run project code. Native stdio RPC already owns a verified working directory, process lifetime, pipes, stderr and cancellation. File tools already resolve protected paths, gate actions and return redacted public evidence.

## Goals / Non-Goals

Offer opt-in language assistance on authorized files and preserve a truthful edit receipt when the server is unavailable. Keep installation, server updates, automatic code actions and confinement of configured programs out of scope.

## Decisions

- Use an explicit per-language command and extension list in the immutable configuration snapshot. Validate before admission. Only advertise a usable backend and check the exact directory again at spawn.
- Share the process worker with stdio RPC and keep protocol codecs and client state separate. Synchronize one bounded active document per language, release it when changing documents, and cache only a bounded diagnostic result for the matching document. Discard private paths before presentation.
- Apply the language decision and file-read policy before processing the source. Filter result locations through the same root and permission checks as direct reads. Server replies never grant edits or commands.
- Capture diagnostics around an approved mutation. Count only new errors and warnings and keep diagnostic limitations separate from publication. Preserve ordinary no-server costs.

## Risks / Trade-offs

Push diagnostics can lag, be incomplete or never arrive. Use a bounded observation and require relevant evidence before claiming a clean file. Discard stale or uncorrelated replies. Tool output is untrusted data. Arbitrary configured executables have process authority, including access beyond the files Kuru sends.

## Integration contract

Follow [LSP 3.17](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/) for Content-Length framing, initialization, UTF-16 positions, document synchronization, diagnostics, navigation and shutdown. Bound message bytes and service requests, retain process ownership through cancellation and refuse workspace edits. The ordinary and native test tasks provision the already pinned Taplo fixture independently from application builds.

## Operational surface

Configuration opts in by language, command and extension list. The native language tool and edit receipts show authorized answers, counts, unavailable operations and missing command names. Headless permission reviews remain structured refusals. User documentation describes authority, setup, limitations and diagnostics.
