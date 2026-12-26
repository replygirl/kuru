# Design

## Context

The personal owner already keeps a checked physical identity and a separate history. A part's project access can open a matching personal handle only for an approved destination. Existing personal note addresses include the mode and owner.

## Goals / Non-Goals

Use that owner for one independently addressed collection per person. Keep ordinary mode behavior unchanged unless a mode opts in. Interpretations, unreviewed suggestions and private reasoning do not belong in a confirmed profile. Keep search and changes to shipped mode declarations separate.

## Decisions

1. Store typed entries in the personal messages table under a reserved profile address. Stable sequences and role selection support bounded reads before decoding. A new schema or a store per project would duplicate indexing and recovery machinery or fragment the person's profile.
2. Issue independent access from the effective mode grant. Direct authors may append. An eligible reader may instead suggest a change for human review if its mode allows that. Giving every reader direct writes would make confirmation ineffective.
3. Reuse the personal writer and receipt path. Keep review state in the private inspection panel and compare the selected store and version on confirmation. A persistent second review queue would need independent cleanup and failure recovery.
4. Keep human maintenance on the explicit personal route. Requiring a project, mode or account to remove an entry would strand the person when that route is unavailable.

## Integration contract

The service checks identity, address, writer and expected state on the live personal view. The client validates the project, recipient and effective grant. The owner admits only authorized row classes before returning text. Bounded pages carry enough information to reject a stale continuation. Project state and personal history stay distinct.

## Operational surface

The explicit personal profile command manages human entries. The private terminal review stays outside the conversation. Approval checks the exact reviewed change, destination and source. Personal backup, export, restore and purge use their ordinary scope.

## Risks / Trade-offs

- [Stale approval] → compare the inspected state under the owner's write guard and require current project and recipient evidence.
- [Disclosure across modes] → separate unconfirmed suggestions and direct additions from confirmed records before projection and before counting omissions.
- [Leaking tool inputs] → omit private profile arguments from reusable project context and keep human review outside the conversation.
