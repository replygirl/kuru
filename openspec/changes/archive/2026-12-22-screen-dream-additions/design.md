# Design

## Context

The planner receives both direct proposals and final hook output. The equal-peer constructor already enforces the input byte bound and removes repeated exact leading wrappers. Stored replies already have a speaker field independent of display text.

## Goals / Non-Goals

Keep screening local to additions. Existing topology, authored profiles, notes and model behavior remain outside it. Accepted text and the preamble stay byte-stable.

## Decisions

- Check the bounded authored tail after exact canonical unwrapping. Filtering the assembled instruction would reject Kuru's own preamble.
- Use a separate compatibility-normalized comparison string and explicit rule names. Matching single role words would reject ordinary framework vocabulary. A model judge would introduce cost, nondeterminism and authority over peers.
- Keep invalid proposals out of the candidate and report screening failures by ordinal and reason. Including the raw proposal in diagnostics would repeat the impersonation. A later capacity failure can identify a name that passed screening.
- Carry message origin through the existing transcript projection. Renaming previously stored parts would alter history and leave the underlying ambiguity intact.

## Operational surface

There are no new privileges or processes. The user sees the existing report and terminal with accurate identities. A real terminal fixture exercises the saved-session path.

## Risks / Trade-offs

- [False positives] → Test normal tendencies from every built-in mode and explain the specific refused forms.
- [Paraphrases outside the rules] → Describe limits and retain deterministic permission, budget and memory controls.
- [Stale transcript rendering after relabeling] → Include provenance in rendering decisions and exercise the existing transcript cache.
