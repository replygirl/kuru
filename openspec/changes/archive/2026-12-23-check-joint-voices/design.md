# Design

## Context

A relationship is already a live actor with its own memory. Focus can ordinarily select it and supply contributions from its members. Ordinary drafts may contain details their authors would leave out of an agreed proposal.

## Goals / Non-Goals

Keep agreement local to the turn and permit an independent dissenting bid. No new relationship storage, extra moderator, policy branch tied to a framework name or automatic changes to existing casts.

## Decisions

- Add a small closed choice to the existing edge rule. A global toggle could not distinguish a speaking alliance from a disagreement between two other voices.
- An admitted member chooses one current relationship and exact words. Keep the latest bid per member during the turn. A semantic similarity check or extra inference would give another actor power to infer agreement and require a wider audience.
- Reuse the existing grant, routing, consent and budget paths. Send the checked proposal through the contribution channel and bypass ordinary draft collection for this voice. Deriving a proposal from similar drafts would share words that were never offered.
- Refuse an explicit target that requires contributions before dispatch. Sending a directed request to other members would silently expand its audience.

## Risks / Trade-offs

- Slightly different phrasings fail to match. Each member still has an independent voice and may explicitly share a proposal through the ordinary permitted route.
- Focus and consent can change within a turn. Check again at selection and delivery, with zero stored authorization for later turns.
- Earlier declarations need their exact baseline. Keep the original behavior when no voice rule was selected.
