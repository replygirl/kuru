# Compare the final edit plan before staging

## Context

The edit planner validates individual contexts. Valid hunks can still cancel one another when assembled. Publishing that result changes the file identity and consumes a checkpoint even if the original bytes are preserved. In the third live comparison one successful edit was followed by an unchanged file. The trace omits arguments, so the local reproductions establish a possible cause only.

## Decisions

Compare the complete bounded output with the captured source at the end of hunk planning. Report an actionable error without including source text. This keeps all existing context and size errors, permits an unchanged hunk alongside a real modification and covers adjacent hunks that cancel. The checkpoint store recognizes exact retries before invoking that planner. Keep write, undo and replay behavior intact.

## Operational surface

Direct CLI users and actors see the same local error when the plan would preserve every byte. The existing project root, permissions, checkpoint directory and build targets apply. No server, additional binary, secret or network access is involved.

## Risks / Trade-offs

An idempotent repeat with a fresh operation identity will now get an explicit unchanged result. This additional comparison reads at most one bounded file from memory and requires no new filesystem access or allocation.
