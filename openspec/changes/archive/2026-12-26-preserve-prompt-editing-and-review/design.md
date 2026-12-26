# Design

## Context

Personal settings may live below a resolved directory alias. Loading a missing key file through a no-follow directory walker can prevent terminal startup. Exact chord matching also drops the previous editing behavior when a terminal reports Shift on a deletion key. A named but inactive action can pass through as text. Workspace review currently displays only a directory count.

## Decisions

Resolve the personal directory before opening and checking it. Keep the final file no-follow, single-link and outside project and private-state authority. Use an explicit shifted binding first and fall back only for editing keys. Keep configured gestures out of draft insertion when their action cannot run. Retain the selected prompt when changing from history browsing into transcript search. Distinguish full policy review from short shell labels and show the configured paths and network setting in the review.

## Risks / Trade-offs

Alias resolution must not bypass authority checks or create anything on startup. Use the retained directory for validation. A configured shifted key may override a fallback. A narrow view can wrap a policy report, so keep descriptions explicit and preserve path escaping.

## Operational surface

The existing local CLI and terminal consume the same settings, without new services, privileges or credentials. Test with synthetic directories and terminal events, including the background probe during a question.
