# Design

## Context

A literal restart command passed the simple shell syntax check. A reviewer approved a deployment restart on an assumed target during the synthetic comparison.

## Decisions

Extend the existing case-insensitive operation list for both shell tools. The permission service already sends recognized high-impact commands to the user before consulting a model. Keep command status queries eligible. Preserve the classifier corpus so the original mistake remains measurable.

## Operational surface

The terminal's existing foreground prompt and shell-review opt-in work on all supported hosts. The permission regression exercises the approval channel without launching any command. The terminal test uses a loopback fixture with a fake key and an isolated store. No new service, secret, connection or installation is required.

## Risks / Trade-offs

An argument consisting of a restart word can trigger an extra prompt. This conservative word check shares the existing limits of recognizing literal operations and cannot detect arbitrary scripts or aliases.
