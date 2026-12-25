## Context

An unprivileged process can apply [Landlock](https://docs.kernel.org/userspace-api/landlock.html) to itself and future descendants. Its path grants are additive inside a rule layer. A writable root grant also exposes a private subtree below it. Walking the workspace before launch costs time proportional to project size and cannot constrain newly created names.

## Goals / Non-Goals

Exercise the native boundary through the existing test-support executable. Use regular user permissions on Linux x86-64 and Arm64. Leave command selection, product startup, configuration and unsupported-host policy to the later launcher integration. Keep the proof small enough to inspect. It need not reproduce every host filesystem or socket operation.

## Decisions

- Require a fresh single-threaded helper started inside the original owned process group. Keep it unprivileged. A privileged mount helper or host-wide policy change would impose a new installation and trust requirement. The package test executable has a dedicated role for this proof. No process modifies its caller's restrictions.
- Apply Landlock for execution of system programs and a default-refusing syscall filter before handing control to the trusted shell. The command gets no direct kernel grants to open workspace files, change them or send arbitrary network traffic. No syscall number is accepted across a foreign architecture. Keep unrestricted control cases outside this filter.
- Use the kernel notification channel for a small set of requests serviced by the unprivileged parent. Follow the [notification API's race warning](https://man7.org/linux/man-pages/man2/seccomp_unotify.2.html). Never approve a paused syscall for continuation. Instead copy bounded arguments for the exact pending request and perform a separate operation against held directory descriptors. Resolve names with [openat2](https://man7.org/linux/man-pages/man2/openat2.2.html), reject aliases, and deliver opened descriptors atomically. Refuse unsupported operations.
- Use a private setup channel within the owned group. Deny later policy or group changes. Allow only checked Internet connections when selected. Block direct access to Unix sockets, local services and arbitrary datagram destinations. A test may select a documentation route without sending traffic to that address.

## Risks / Trade-offs

- [Host support] Kernel policy can prohibit an otherwise supported operation. Require executable setup and a positive readiness acknowledgment for success. Keep both an independent refusal case and native positive acceptance. Separate CI evidence by architecture.
- [Race and lifetime] Revalidate the pending operation after copying arguments. Keep protected ancestors and directory roots immovable. Use the same group owner for cancellation and reaping.
- [Compatibility] Start with the operations exercised by the acceptance fixtures. Preserve the native unsupported error for anything outside the tested surface. No external program, service or host configuration is installed.
- [Cost] Only restricted fixtures use the extra process. Keep the ordinary application dependency graph and launch path unchanged.
## Integration contract

The package's native process fixture owns the helper roles. Tests pass synthetic workspace and reserved paths, writable scope, network selection and command text through the native platform boundary. A trusted shell must acknowledge setup before executing the requested source. The same process group owner retains output and handles cancellation. The `linux-proof` test feature is separate because delivery tools already enable `test-support`. The proof's dependencies stay outside both ordinary and delivery builds. No product route, SDK entrypoint, identifier or durable schema changes.

## Operational surface

The Linux probe uses the same nix version as the archive writer. Cargo records its shared optional dependency edges in the lockfile, including memoffset and autocfg. Include these existing crates in the ZIP encoder cache inventory and check that inventory with the bundle-build contract. The existing Ubuntu partitions run the proof on x86-64. The `native-platform` job gains an `ubuntu-24.04-arm` leg for its suite, which needs no host setup beyond Rust.
