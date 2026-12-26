# Design

## Context

A structural scan, a command with partial authority and a conversation each see different pieces of a configuration. Revalidating omitted fields against defaults confuses those states.

## Decisions

Validate the proposed value even if a later layer masks the edit. Keep reference expansion conditional on the consumer. Preserve managed locks on active settings. Require a checked outside directory for optional guidance. Report alias problems only in the matching local command or request.

## Operational surface

Local CLI and terminal with the existing installed binaries and supported architectures. No listener, runner topology, credential, version, network limit or new environment variable is required. Test projects are temporary and all credentials are synthetic.

## Risks / Trade-offs

Reaching a project through a link could elevate repository guidance. Keep lexical and resolved exclusions, including the private state boundary. Omission messages must never print resolved values.
