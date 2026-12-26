# Verification

## 1. Closed declarations [critical]

- [x] 1.1 @integration (agent) round trip a synthetic policy and challenge malformed roles and opening choices -> All four new core integration cases passed. The fixture round-tripped independent choices and profile generations. Twenty malformed, positional, oversized, duplicate or unauthorized choices were rejected at their own key. Bid tie cases distinguish a unique winner, missing bidder, maximum tie, lower tie and explicit target.
- [x] 1.2 @equivalence (agent) run the reference generation, seed and pure behavior pins -> The full core task passed 198 tests. All four seed digests and the synthetic compiled policy revision pins matched their earlier expected bytes. For each shipping mode, its explicit reference and implicit defaults agreed on seeds, activation, participation and facing. Core lint and typecheck passed.

## 2. Current work [critical]

- [x] 2.1 @runtime (agent) capture the opening, direct address, retained mail preference and older session in a real project store -> All 47 runtime cases passed across opening, activation, eligibility, work, participation, conditions, conversation and arrangement. A new fixture resumed an earlier real Dolt session with no waiting key, chose authored order over its previous speaker, saved only an admitted outstanding recipient, then asked that actor first. A directed or exact one-voice request used one provider invocation. A held tier could neither join nor expand a tools grant.
- [x] 2.2 @eval (agent) compare fresh, stale, blank, tied and contradictory bids and a late change against actual requests -> Captured scripted requests contained the sender’s register only on its own ordinary work. Fresh competing bids honored a tied focus, ignored stale scores and rejected a blank reason. A stronger late report changed the speaker before text only, with no earlier private receipt in the new request. The winning reason and score matched the events.

## 3. Integration

- [x] 3.1 @regression (agent) run nearby runtime cases, format, lint, type and policy checks and read the author reference -> Host core and runtime all-target lint and typecheck, Windows target runtime lint, repository format checks, docs build, links and artifact checks passed. The final core library and openings rerun passed with equivalent punctuated commands and rejection of duplicate direct phrases. The author reference gives the ordering and size boundaries. Strict change validation and a clear apply gate preceded implementation.

- [x] 3.2 @regression (agent) focus a peer in a ranked mode whose current bids decide -> A review found that any live focus lifted the tiers even where focus cannot direct the turn. A new real-store case let a lower tier answer before the correction. Under `target_then_bids` only the first tier is asked and answers, whichever tier holds the focus. Under the reference precedence focus still lifts the ranking.
- [x] 3.3 @regression (agent) declare a continuity margin beside `target_then_bids` -> A review found that the accepted margin had no effect. A new real-store case chose the stronger bid at a difference of 0.05 with a margin of 0.2 before the correction. The previous speaker now continues within the margin on its own positive bid and yields outside it. Without a declared margin, and for a silent turn or a tie at zero, the previous speaker still has no priority. The design note had left continuity to the reference choices, which could be read as excluding it here. The correction follows the durable requirement instead, which lets a previous speaker within the declared margin continue and makes no exception by precedence. The alternative was to refuse a margin beside this precedence when the mode is declared. The design note now states the behavior.
- [x] 3.4 @regression (agent) engage a relationship by cue in a ranked mode whose current bids decide -> A review of 3.2 found that a relationship outside the first tier could answer although its members were never asked for a draft. A new real-store case let that relationship answer at its declared 0.7 before the correction. Under `target_then_bids` it now competes only when the open tier has all of its members, and the reply request then carries both contributions. With no member or one member in that tier the first peer answers at 0.5. Under the reference precedence the engaged relationship still lifts the ranking and answers.


### Scope of local verification

The scripted providers and real project stores ran on macOS. Native Windows and Linux, the combined workspace runtime suite and instrumented coverage remain with the integration and native CI jobs. No live account, publication or terminal change was involved.
