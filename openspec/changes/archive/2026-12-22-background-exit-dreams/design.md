# Design

## Context

The foreground driver, actor tasks and provider objects belong to a single process. The shell waits for that process to exit, even after it leaves the alternate screen. The memory service owns storage and retires when its final attachment and accepted work end.

## Goals / Non-Goals

Use existing checked admission, candidate handling and cleanup. Avoid background processes on empty, disabled, reused or failed requests. The worker owns one operation only. No detached Tokio task, scheduler, new persistent job table or second configuration parser.

## Decisions

- Start the same executable with private, independently owned standard streams only at eligible quit. A foreground launcher for every conversation would tax ordinary startup and complicate native terminal and signal ownership. A detached thread would die with the process.
- Hold the existing memory attachment until the new owner proves admission. Release the old driver after foreground cleanup and let the worker obtain a normal independent driver bound to the unchanged session. A lease bypass or blind resume can admit concurrent or stale work.
- Send the captured configuration and instructions directly over a private channel. Bind native workspace and state identities and the configured provider's login generation. Reloading project files could grant different authority. No credentials or work payloads belong in arguments or public output.
- Use the platform's private local IPC to cancel a single random capability, acknowledged after cleanup. A PID file cannot establish continuing authority and a periodically checked flag adds a sampling delay.

## Risks / Trade-offs

- [Concurrent resume] → reject changed admission before starting a dream, avoid retries and leave the completed turn journal alone.
- [Terminal or output held by worker] → use only purpose-built private pipes and independent native process ownership, and prove prompt visibility in a real shell.
- [Unexpected worker loss] → retain the ordinary candidate recovery path. Never promote, abandon or replay from missing evidence.
- [Foreground interruption] → observe the original Run cancellation through foreground cleanup and keep a cancellable handle until successful handoff.

## Operational surface

A launched worker owns a private local endpoint until settlement. The existing memory service, engine, archive, credentials, network configuration and installation layout stay unchanged. The worker does not operate an HTTP listener or persist its handoff. An interrupted update or refused launch cannot authorize an alternate executable or fallback provider.
