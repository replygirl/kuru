# Design

## Context

Each defect has a local cause.

1. A consultation uses the recipient's own provider slot. The Responses transport keeps one pending continuation per slot and clears it when a request ends without tool calls. The recipient's history also assumes that the last assistant message is the one its receipts answer, and a consultation adds a later one.
2. Ending a conflict publishes with the membership scope, which replaces the whole roster. The relationship scope already keeps a running turn's roster.
3. Selection narrows the drafts to eligible speakers before it computes levels, so the links never see other sources.
4. The exchange checks its second speaker inside the second request, after the speaking loop.
5. A fallback considers only later tiers. A recovery starts at a later tier, so the earlier ones are never considered.
6. The behavior goldens and the prompt list were not extended with the policies and prompts the original change added.

## Goals / Non-Goals

**Goals:** Correct each cause where it is, for every provider and mode.

**Non-Goals:** New statements, a different speaker election, retries of a failed second speaker, or changes to built-in casts.

## Decisions

- **Consultations get their own provider slot.** Compaction already does this with a suffix on the actor key. Keeping the pending continuation inside the transport was rejected: it would have to be repeated in every provider, and it cannot tell a consultation from a new turn. Refusing to consult a busy peer was rejected because it withholds a declared ability.
- **Receipts are matched to the assistant message that proposed them,** by call ID, instead of to the latest assistant message.
- **An exchange that cannot take place fails before either speaks.** This is how a denied route already behaves. Once the first answer exists, a failed second request no longer discards it. Cancellation and accounting failures still stop the turn.
- **The label of an unanswered exchange names the speaker and says that the other did not reply.** Keeping the exchange label would claim words that were never said, and dropping the label would hide the declared way of speaking.
- **Tool calls invented by the second speaker are closed as not started.** It was offered no tools, and an open batch would block its next request.
- **An earlier tier is considered only when no later tier remains,** so the declared order and return count keep their meaning. Its answer ends the recovery, as it does on a later turn.

## Risks / Trade-offs

- An older Kuru cannot read the presentation of an unanswered exchange and shows that one record as withheld. All other records are unchanged.
- The recorded version of every mode changes once with this release, because the digests now cover more.

## Integration contract

The Responses transport keeps one native continuation per request actor. Ordinary requests use the actor's memory namespace, compaction adds `#compact` and consultations now add `#consult`. The usage ledger keeps the plain actor ID for all of them.
