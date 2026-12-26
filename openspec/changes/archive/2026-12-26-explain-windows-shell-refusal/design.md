## Context

The Windows process security environment is absent on one hosted Windows release. Another release checks explicit paths but leaves alternate names and newly created protected paths reachable. Advertising active file protection would exceed what either test demonstrates. A Windows Job controls lifetime independently of these access decisions.

## Decisions

Refuse both restrictive profiles before calling the launcher on Windows. Show the same static reason in the advertised authority, approval and result. Preserve normal rejection precedence, managed locks and the existing explicit unrestricted exception. Keep the native probe in the platform tests and require positive native evidence for all promised operations before reconsidering this decision.

## Risks / Trade-offs

A person who needs enforced Windows isolation cannot use this shell integration for that task. Pre-enumerating aliases cannot protect future names. Changing the user's ACLs or copying the workspace would change the ownership or observable file behavior of even simple commands.

## Operational surface

The shared foreground and background entry reports Windows unavailability on both x64 and Arm64. Only the local interactive terminal can offer the existing one-use exception when permitted. There are no new listeners, endpoints, services, credentials or binary requirements. CI still runs the isolated native probes on the established Windows runner images.
