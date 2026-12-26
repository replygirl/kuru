# Design

## Context

The live inbox asks an authorized account to see a disclosure before creating a turn. A pending stop is the opposite action. It can revoke consent before a room has had any turn.

## Decisions

Share the existing sender check with the held-reply path. Keep recording a disclosure and creating invitations exclusive to ordinary intake. Apply a valid withdrawal under the check-in state lock so the last pre-send check sees the revocation.

## Operational surface

The existing local wake-up reads the paired installation’s held Telegram page without advancing its offset. No new process, listening port, stored field or credential is needed.

## Integration contract

The adapter keeps translating addressed Telegram updates into the existing incoming account, conversation, event ID, timestamp and text. The regression drives that API against a local fixture with a synthetic installation. No source credentials or scheduler registration are used.

## Risks / Trade-offs

An old update or foreign account must never undo a newer consent. Check invitation identity, pairing and room times, binding cutoff and plan creation on the same path as ordinary withdrawals. Verify that guest stops apply only to their conversation.
