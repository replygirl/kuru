# Design

## Context

Native Linux x64 CI used multicall coreutils, which reads its own executable during startup. The default syscall denial stopped the ordinary positive control. A general link allowance would also expose protected links, including links under other tasks' proc directories.

## Decisions

- Intercept the two Linux link-reading variants, check the literal NUL-terminated self path and return only the caller's own kernel image path. Do not resume an operation with mutable arguments or inspect a user-selected link.
- Use the already retained proc task directory to pin the requesting address space. Validate the exact notification after acquisition and before use. A replacement PID cannot become the destination. Only copy up to the requested capacity, without a NUL.
- The proc memory interface can otherwise override page permissions. Require a single writable private anonymous mapping covering the entire response. Deny file-backed, shared, executable, unknown, overflowing and split ranges. The listener already defers nonfatal signals during processing. Disallow concurrently runnable tasks sharing one address space, preserving only ordinary process creation and the blocking vfork form.

## Risks / Trade-offs

Thread-dependent programs cannot assume success in this proof. Test thread refusal and ordinary child processes explicitly. Do not enable a product mode, change unrestricted launches or claim support. The check can conservatively refuse an unusual allocator. Error paths preserve the existing refusal.

## Integration contract

The test applies only to a fresh Linux fixture launched through the existing process group, with the original Landlock and seccomp prerequisites and no added privilege. The status handshake, private roots, notification listener and owner remain unchanged. Linux [seccomp notifications](https://man7.org/linux/man-pages/man2/seccomp_unotify.2.html) describe the task and request lifetime. [readlink](https://man7.org/linux/man-pages/man2/readlink.2.html) defines the returned byte count and truncation.
