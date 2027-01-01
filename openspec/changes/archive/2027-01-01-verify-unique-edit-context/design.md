# Design

## Context

The substring iterator advances to the end of a match. An occurrence beginning inside that range is invisible to it. Separately, rejecting overlapping contexts across hunks is intentional, but callers lack instructions on the matching rule and recovery.

## Decisions

Compare the starting offsets of the first and last exact matches in the same immutable UTF-8 source. This avoids manually advancing through Unicode and never materializes a list of matches. Keep the ordered range check over each entire match, including adjacent context. Rejections identify the hunk and a corrective step without repeating file content. Exercise both the connector and the speaker's actual tool receipt.

## Operational surface

The installed CLI uses its existing native worker and displays errors through the tool result. No new credentials, listeners, connection limits, deployment or architecture requirements. The transport check uses an isolated host project and a loopback fixture on a temporary port with a fake key.

## Risks / Trade-offs

A previously accepted ambiguous edit may now require another call. A unique longer match resolves that case. A rejected overlap between hunks can be consolidated without rewriting the whole file. No rejection changes the accepted syntax or bypasses a permission or checkpoint check.
