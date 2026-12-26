## Context

A tool host owns its checked root, exclusion and permission service. Foreground, inline and retained jobs run through the same host after argument rewrites. Sessions reset grants on selection. Existing shell execution can be allowed by a reviewed rule, a command-line fallback or a human decision.

## Goals / Non-Goals

Keep that single point of authorization and preserve its ownership guarantees through a change of execution policy. This stage makes absence of enforcement observable and safe. Platform mechanisms and actual kernel refusal tests belong to the following native changes. Hook and MCP process authority are independent.

## Decisions

- Carry the profile, opt-in network setting and literal cache roots in one typed shell table. The existing snapshot tracks the flag and per-leaf origin and records the managed profile constraint. A second configuration reader would miss leaf overrides and trust provenance.
- Keep the session choice with the permission service, and bind each checked invocation to it. Calls with settings different from the launch policy cannot consume or mint remembered shell grants. Restoring the original profile can reuse its matching grants. Mutating a shared host while jobs run would let a late decision affect a different command.
- Route the immutable arguments through the existing gate after hooks. For a refusal, request a fresh one-use human answer through the same sender. Revalidate the policy, root and deny decision before the exception. A model argument or a reusable grant could broaden an unrelated call.
- Keep the default path free of filesystem probes beyond the existing checked dispatch. Use typed pre-launch refusal until a platform supports a profile. A successful parser or executable lookup alone cannot establish kernel enforcement.
- Keep permission feedback bounded and redacted. Explicitly distinguish unsupported setup, uncertain effects and the approved exception. Ordinary nonzero exits alone are insufficient cause for prompting.

## Risks / Trade-offs

- [Incomplete enforcement] Reject restrictive requests before command dispatch until an enforcing implementation ships on that host. The selection remains available so the person can inspect and correct it.
- [Replay after changed authority] Scope the one-use decision to the same checked operation and discard it on cancellation or changed state.
- [Loss of useful previous approvals] Preserve the existing grant digest for unchanged defaults. Include all explicit policy changes in the route context.
- [Stale session state] Session reset restores the launch profile. Restrict switches to idle human input.

## Interaction contract

The launch flag and command registry expose three finite choices. A query shows current authority. The picker rejects invalid input with a fixed usage message. Approval text includes effective scope and the chance of prior effects. A declined or unavailable answer leaves the first result and draft usable.

## Integration contract

The connector consumes only a checked configuration. The provider cannot select the profile. All three launch paths use the same checked profile and authorization, including after pre-tool hooks. A one-off never changes process configuration or writes the permission store. Jobs retain their originating choice independently of later changes.

## Operational surface

No additional process, daemon, private store or privileged component starts in this stage. The existing owned shell is used only for unrestricted execution or after an exact human exception. An unsupported profile refuses before a command or job can start. Native checks use temporary roots and synthetic files.
