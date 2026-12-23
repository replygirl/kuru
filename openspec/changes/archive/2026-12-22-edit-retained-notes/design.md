# Design

## Context

The checked writer already supports a part’s conditional revision. Human inspection resolves archived and relationship identities across alternate layouts. The terminal currently renders inspection as JSON.

## Goals / Non-Goals

Use the existing service and transaction for one human change. Keep the provider, composer, dream promotion and purge outside that operation. A general history browser, rollback and search are separate changes.

## Decisions

- Distinguish the person and driven part in the typed request. A part keeps its current session proof, exact wording reference and active-owner checks. Giving human authority to the model-facing facade would bypass those constraints.
- Recheck owner and location under the writer. The interactive action compares the text the person saw. Replacing by deletion and append would break sequence identity and risk partial updates.
- Keep historical wording only in Dolt. Distinguish author and note in the revision evidence. A small current marker binds the exact owner and content for indexed, opt-in notice reads. This avoids scanning project history on every actor call.
- Give the modal its own text and explicit action. Encoding replacement text as a submitted slash command would let pasted controls or later recall replay it.

## Risks / Trade-offs

- Concurrent edits or a moved candidate base → bind the displayed wording and test a candidate across a committed live correction.
- Lost service reply → use one existing request-bound outcome and verify the resulting head, including under attachment loss.
- Large historical content → bound the operation by count and serialized size and expose omission or an explicit refusal.

## Operational surface

The installed Kuru binary edits through the ordinary owner of the project’s local bundled Dolt store. It uses the existing checked private socket or pipe, connection limits and supervisor. There is no new network bind, external runner, container, credential, binary or target architecture. An old private service must retire before clients using the new typed operations attach. Native terminal fixtures run the platform binary with isolated project state.
