## Context

The profile gate already captures final shell arguments, managed constraints and the permission stamp. One Unix worker owns the root process group, its admission permit, cleaned streams, command clock and cleanup handoff. A background job becomes live only on the worker's launch signal.

## Goals / Non-Goals

Keep the permission decision separate from native enforcement. Preserve the unrestricted implementation and command environment, existing timing and cancellation, and independent hook and MCP authority. This change concerns macOS. Windows and Linux retain explicit setup refusal pending their enforcing changes.

## Decisions

- Use the fixed system launcher `/usr/bin/sandbox-exec` with a generated deny-by-default policy. All directory paths are separate parameters. Interpolating a project-controlled path into policy source could change the policy. Connector policy supplies the same protected names as file tools. The platform handles native matching and process launch details without interpreting profiles.
- Start inside the existing group worker with null input, captured output and an explicit minimal environment. A trusted shell sends a fixed readiness byte before handing the original command to the interpreter. Checking for an installed executable alone cannot establish that the kernel accepted this policy. A failed setup cannot run the user's command. A later timeout or lost pipe cannot prove the operation never began.
- Give workspace-write a uniquely named, retained scratch directory. Revalidate user and configured roots and private reservations in the worker. Protect the names of inaccessible paths and their ancestors against relocation. Do not sweep entire trees to infer security from the absence of links.
- Deny session and process-group changes. [XNU's spawn implementation](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/kern_exec.c#L4194-L4210) can set these properties directly, so this policy also denies that API. Ordinary fork and exec remain available. Network permission allows outbound IP communication with narrow resolver access while withholding local sockets and loopback connections to Kuru. Protect the private service directory prefix against deletion even if someone grants the temporary parent. Also exclude other commands' scratch directories and the [macOS Keychains directory](https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains) under a writable home tree.
- Treat a nonzero exit with permission diagnostics as a possible refusal. Those diagnostics come from the process and grant no authority. Review the unchanged, complete command once and label prior effects as possible. Decline, lost authority and cancellation never authorize another attempt. Background completion cannot issue a delayed terminal prompt.

## Risks / Trade-offs

- [Deprecated launcher] This native launcher may change or disappear. Require a new enforcement acknowledgment on every call. Never fall back on an unenforced command.
- [Process compatibility] A utility that depends on the Darwin spawn API can receive a denial. A broader rule could let a child leave the retained group.
- [File aliases] Native path rules do not retract file contents already exposed under a separate public hard link. Preserve the private storage layer's single-link checks. Document this limit and the existing Unix pathname race with unrelated same-user processes.
- [Sensitive arguments] Keep policy paths and helper diagnostics out of errors. Use fixed failure categories and existing projected, bounded result text.

## Interaction contract

Foreground, inline and job views identify the requested or applied scope. A one-time retry explicitly names unrestricted authority. A refusal before command start and a possible denial after effects use different language. An ordinary failed command does not trigger review merely because it exited nonzero.

## Integration contract

Keep the permission evaluator, immutable post-hook arguments, current operation sender and checked native root. Background and foreground execution use the same launcher. Unsupported setup is a launch refusal, while timeout, cancellation and cleanup still use their original ownership paths.

## Operational surface

No privileged helper, host policy edits, user installation, downloads or persistent state are introduced. The system launcher is selected by absolute path. The installed-runtime fixture exercises the real executable after installation and replacement with a synthetic state directory and an empty tool path.
