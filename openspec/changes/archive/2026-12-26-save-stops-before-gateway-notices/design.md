# Design

## Context

The receiver routed each message through the first audience notice before handling commands. An unacknowledged notice prevents a turn but the receiver can still mark the input handled. That ordering can discard a withdrawal.

## Decisions

Keep shared sender checks ahead of the ordinary first notice. For an explicitly addressed stop, save the off decision before sending the notice. Acknowledge the disclosure only on a confirmed send. Keep confirmation replies subject to that same gate. Ordinary messages, workspace trust and speech behavior stay as they are.

## Operational surface

The existing receiver owns a single local profile. No new ports, secrets, processes or user approvals are needed. A temporary token selects only its named platform for that receiver.

## Integration contract

Use the existing addressed update and account identities. A loopback Telegram service accepts or refuses the initial notice. Both tests run the existing foreground command with a synthetic token and a fixture scheduler, then invoke the original job key after shutdown.

## Risks / Trade-offs

When a platform cannot receive a reply the person may not know the stop took effect. Explain how to check the saved plan and how one receiver per profile governs the saved channels.
