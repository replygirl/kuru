# Design

## Context

The retained project tree resolves a linked workspace to its memory root and reads a private stop flag per directory. The personal store has a durable identity and fresh physical instance after restore. Connectors retain the login identity separately from the approval key.

## Goals / Non-Goals

Keep a single project decision independent of provider credentials. Limit this change to selection and disclosure checks. Actor grants, context and dream publication follow separately.

## Decisions

- Extend the existing private choice with an optional answer. A repository setting could grant itself access. A session row would repeat the question across worktrees. Serialize updates with the existing lock and reject stale selections.
- Bind activation to the selected identity and physical store. A boolean would survive restore or replacement. Keep disabling available even when the selected store cannot open.
- Reuse verified connector destinations and private records with the project, personal identity and physical instance in their key. A plain provider name cannot distinguish accounts or endpoints. Keep unverified destinations withheld.
- Show the offer by the composer workflow without a blocking modal. Ordinary turns remain usable while the answer is pending. Use the shared command registry and allow changes only when idle.

## Integration contract

The runtime checks the retained workspace and project binding. The memory package owns the switch, identity verification and service attachment. The terminal supplies user actions and existing private recipient checks. A recorded switch alone never authorizes a different recipient.

## Operational surface

Inspect with `/personal`, change with `/personal on` or `/personal off`, and review a new recipient before `/personal approve`. Personal lifecycle commands remain available independently. A failed switch leaves conversation controls usable.

## Risks / Trade-offs

- [Risk] A stale or truncated offer could authorize unseen content delivery. → Check the exact destination and choice, and require explicit review when the recipient was unavailable.
- [Risk] Checking a disabled switch adds service startup to ordinary sessions. → Read only the private project choice until enablement. Never open personal storage for an unanswered or disabled launch.
