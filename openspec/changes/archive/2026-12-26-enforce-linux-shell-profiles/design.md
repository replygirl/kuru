## Context

On the hosted Linux x86-64 job the kernel fixture delivered files and network refusals through the parent's private descriptor channel. The same test proved that a common multicall utility needs its own executable path. The existing macOS application path already waits for a trusted readiness byte and withholds the operation on setup failure.

## Goals / Non-Goals

Keep the kernel integration behind the platform boundary. Restrictive commands run with the caller's ordinary user identity. Preserve the existing unrestricted launcher and avoid host changes or another installed binary. A general syscall compatibility layer and unrestricted development tools are outside this mechanism.

## Decisions

1. Re-enter the exact running image on Linux before async startup. An ordinary path could point at a replacement between admission and execution. A host that has not registered the early entry cannot launch a helper. Existing async memory-only hosts retain their dispatch path.
2. Keep the group leader as the listener. A private channel gives the trusted child one listener handoff before the final filter and interpreter exec. A filter installed in the conversation process would interfere with every runtime operation. The group keeps ownership until the listener and all descendants are retired.
3. Recheck each retained identity when constructing the listener's directory set. A path-only handshake could silently change authority after admission. Only the broker opens regular workspace files with scoped kernel resolution. No syscall response authorizes a second dereference of a caller-provided pointer. A recursive path grant could expose protected descendants.
4. Reuse the existing filtered file, network and image operations. The broker consumes the existing names, prefixes and exclusions. Its only write into a task is the proven bounded own-executable response, which requires a single runnable task per address space. Thread creation stays denied. Turning on outbound network still withholds local services.
5. Keep startup evidence separate from child status. An error before readiness blocks the source. An error after it can represent a partial effect. Rendering a blanket retry for an ordinary nonzero exit would repeatedly request authority without justification.

## Risks / Trade-offs

- A restricted application may require threads, permissive link traversal or additional host libraries. State these constraints and preserve the existing one-use attended decision for eligible refusals.
- Directory changes during launch can invalidate a grant. Reject unprovable identity and require evidence of each applied policy.
- Architecture-specific syscall sets and host policy vary. Keep the real native fixtures on each architecture and test refusal without claiming support from compilation.
- Child and broker overhead applies only to selected restrictions. Avoid workspace scans, persistent workers and extra startup work in the unrestricted shell.

## Operational surface

The native application or compatible host launches its own exact image on Linux x86-64 and Arm64. The helper needs ordinary unprivileged kernel support for Landlock, seccomp notifications and checked descriptor transfer. It opens no listener address and inherits no account token, module path or API key. Each restricted operation owns one descriptor channel. Native jobs exercise the same process-group and fixture code on hosted machines, with no container, elevated launcher or system settings change.

## Integration contract

The embedding sample invokes the reserved dispatcher on the original thread before starting Tokio. The platform layer handles the exact binary and checked OS directory identities. The connector still selects the declared policy. A Linux child must establish both filters, transfer its private listener, revoke setup access and prove successful loading before requesting user code. An existing asynchronous memory dispatcher remains valid for hosts that do not need a restricted shell.
