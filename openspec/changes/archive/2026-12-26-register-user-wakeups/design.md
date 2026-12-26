# Design

## Context

An occasional user task should not need an open terminal, a resident Kuru timer, a network listener or an administrator installation.

## Goals / Non-Goals

Expose a narrow per-user operation. The application chooses the installed path and arguments and checks its own private settings on every launch. The native layer receives no credentials, message destination or prompt.

## Decisions

- Use calendar intervals and a short-lived process. A Kuru sleep loop would leave a resident process after the terminal closes.
- Address one opaque key at a time. A shared edited crontab would put unrelated entries at risk.
- Use launchctl with a LaunchAgent, systemctl with a user timer and service, and schtasks with a current-user interactive token. Each supports direct executable invocation. Going through a shell would give a path or argument command authority.
- Reuse checked file publication, owned execution and explicit cleanup. Normal local tests use fixtures and serializers. A fresh temporary label on hosted CI exercises the real manager without messaging.

## Integration contract

The caller serializes changes per registration, supplies a dedicated random identifier and stores contact policy separately. Only a successful registration permits enabling a schedule. Disable policy first so a delayed wake-up cannot authorize contact. Empty or removed state can never request registration implicitly.

## Risks / Trade-offs

- [No login session or user manager] → Fail with a scheduler-specific diagnostic.
- [Scheduler interprets path syntax] → Escape the native format or reject an unrepresentable value, test spaces and metacharacters.
- [Command or publication fails halfway] → Retain checked names and do cleanup after failure. Report failure to the caller, even if the outcome is uncertain.
- [Missed, duplicate or early starts] → The caller must still reserve each due slot once against its own persisted clock.
