# Design

## Context

The built-in Windows launcher already has a retained worker, a finite environment, explicit handles and an owned Job. The [earlier probe](https://github.com/replygirl/kuru/blob/cf7fe9978c3c23d12fd418eb39e53e12f88914fd/openspec/changes/archive/2026-12-23-probe-windows-command-boundary/design.md) found that exact path denials missed aliases and new descendants. The ordinary file tools already check literal paths against pinned directories, expanded Windows names and a full private-tree exclusion.

## Goals / Non-Goals

See the [proposal](proposal.md). Keep launch cost independent of repository size. Every file request must be safe even if a program ignores the supplied PowerShell functions and talks directly to Kuru. Supporting every filesystem API or cmdlet switch would require a different Windows filesystem.

## Decisions

- Use a fresh [AppContainer identity](https://learn.microsoft.com/en-us/windows/win32/secauthz/implementing-an-appcontainer) with only the necessary startup capabilities, plus outbound internet if selected. Confirm the effective token and Job before releasing source. A Job by itself governs lifetime. Installing an optional filesystem driver, changing firewall settings or using a shared package would add authority or persistent state across commands.
- Create one unique profile per invocation. An unregistered SID failed to start on both runners. The registered profile gave PowerShell writable cache and temporary directories even with no project grant. Verify the effective token and Job while the process is suspended. Allow only the fixed startup script and standard imports to use the fresh package storage. At the readiness handshake, remove the registration and require the package directory to be gone before releasing any user code. This gives stock PowerShell a normal private startup area without changing the host's application control policy. If policy or an unavailable module prevents startup, refuse the command. Never adopt a pre-existing registration. A host crash during this short interval may leave a randomly named empty profile. No user source has been released at that point.
- Use registry reads, instrumentation and COM for normal stock PowerShell startup. Keep Windows event logging intact. Check the exact enabled capabilities and the effect of opting out of All Application Packages using [AccessCheck](https://learn.microsoft.com/windows/win32/api/securitybaseapi/nf-securitybaseapi-accesscheck) with positive and negative grants on the suspended token. Refuse failed checks. The direct class 46 query returned Win32 error 87. With [internet access](https://learn.microsoft.com/windows/security/operating-system-security/network-security/windows-firewall/troubleshooting-uwp-firewall) enabled add only the Internet Client capability. Do not request private networking or a loopback exemption.
- Give the child no blanket grant on any project directory. A directory permission for file creation also permits future protected names. Applying permissions throughout a checkout changes user files, and a snapshot would hide concurrent updates, delay background writes and need conflict resolution. Instead, reuse the checked file path operations on the owning worker for each request. No file handles, raw system errors, extra private records or provider settings flow to the child.
- Use preconnected directional handles from the private [Windows pipe boundary](https://learn.microsoft.com/en-us/windows/apps/develop/communication/interprocess-communication). Send the command only after a positive handshake following module imports. Mixing command-channel bytes with terminal input or output would permit ordinary output to become file authority. The PowerShell functions provide familiar commands. Only Rust chooses roots, validates paths, limits payloads and enforces read-only or write access. Nothing parses user source to decide what to allow.
- Keep the native child, channel lifetime, policy and scratch with the existing owner through Job cleanup. Retain Windows registration from creation, even across a later identity lookup failure. Treat an attempted release of the final byte as potentially effectful. A background command can exit before a transport error is observed. Its Job being empty cannot prove that it never started. An automatic retry could repeat live writes.

## Operational surface

On native Windows x64 and Arm64 each restricted shell uses the installed Kuru executable and the system's Windows PowerShell. The retained worker owns one Job and two one-way application handles in addition to normal standard streams. Frames are sequential with one outstanding request. No service, network bind, secret or machine-wide permission change is required. Existing foreground deadlines and background admission still apply.

## Integration contract

kuru-platform owns Windows identity creation and checks, process handles and Job settlement. kuru-connectors owns the finite environment, module prelude, checked path operations and command protocol. Parent and child exchange length-bounded UTF-8 text and file bytes through inherited handles only. A dedicated ready signal precedes command delivery. The same stock executable and ordinary and restricted synthetic controls run on both native runners.

## Risks / Trade-offs

- [Host-specific Windows support] → Exercise both native Windows architectures, including a control without restrictions. Refuse missing prerequisites before sending code. Publish only scope demonstrated by fixtures.
- [Convenience functions cover part of the PowerShell API] → Describe the literal file operations, size limits and command examples. Explicit .NET and native application I/O may be denied. Unsupported arguments must fail visibly.
- [Untrusted child input and output] → Use bounded frames independent of stdout and stderr, a fixed operation vocabulary, checked path components and single-link regular file handles. Never forward paths to an interpreter or add a listening service.
- [Cancellation races] → Check cancellation before any new host effect and keep any admitted operation under the retained owner until it settles. Do not claim a completed cleanup from an unconfirmed Job.
