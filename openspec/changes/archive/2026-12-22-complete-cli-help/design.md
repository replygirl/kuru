# Design

## Context

Clap already parses the command tree. Usage translates it for completion and the manual, but the pinned manual renderer omits flag choices and after-help text.

## Goals / Non-Goals

Keep the command descriptions, finite values and examples close to their definitions. Preserve accepted spellings and the existing five-file release envelope. Keep model and effort IDs open and pure inspection independent of project data. No new CLI behavior or live completion source.

## Decisions

- Use CLI metadata for descriptions and examples so each renderer can reuse them. Avoid a second hand-authored manual.
- Reuse the core mode list and provider validation data. A CLI-side parser can expose choices while retaining the existing mode parser's spelling rules. Core stays independent of Clap.
- Supply missing manual details from the built command tree. Test the emitted output to catch projection loss as well as empty declarations.
- Walk the tree and exercise examples under parsing only. Avoid executing any example that removes data or requests process authority.

## Operational surface

The same local binary handles help, completion answers and man page generation on each native platform. These paths read their command definitions in process and need no service, bind address, secrets, private data or installer changes. Retain the existing script, input and output limits.

## Risks / Trade-offs

Long global descriptions repeat on subcommands. Keep them concise and check actual line widths. Usage conversion can lose nested metadata, so exercise nested formats and positionals through the installed answer protocol. Verify examples in isolated paths with fake providers or the offline demo where execution is appropriate.
