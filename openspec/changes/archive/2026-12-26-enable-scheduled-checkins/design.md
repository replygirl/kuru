# Design

## Context

The application already owns the receiver lease and current session admission. The OS owns the calendar. A scheduled actor turn belongs to the same project memory as an ordinary reply. A supervisor must never run merely to wait.

## Goals / Non-Goals

Preserve current channel, profile, trust and permission rules. Avoid changes to the wire or SQL. Exclude scheduled dreams, autonomous coding, direct tool approval and voice output.

## Decisions

- Use one local approval and one minute-resolution wake-up per profile. A job per conversation would expose contact metadata and make atomic global limits harder to enforce.
- Read purpose interactively and revalidate the reviewed destination and limits. A purpose in argv would leak into shell history.
- Store the registration key privately before installing the first job, and publish the plan only after a successful install. Off takes effect before cleanup, so an uncertain cleanup cannot restore contact.
- Bind launch to the installed executable or a checked stable package-manager path. Retain profile and data location across updates, and restore the registered user configuration source. Do not capture current credentials.
- Take a snapshot of due work and open accounts lazily. A live receiver retains its existing connection. A stopped one inspects pending withdrawals before model work and publication, without starting a competing incoming stream.

## Operational surface

The person reviews the audience, sender, session, cadence, purpose, cap and stop options. Active and historical decisions are visible under the same local profile. An unavailable native scheduler leaves plans disabled.

## Integration contract

The wake-up selects the existing gateway launch authority. Workspace review, explicit denial, guest restrictions and current session ownership apply to every invocation. OS support is verified on hosted runners with inert tasks. Local subprocess checks use an isolated synthetic scheduler.

## Risks / Trade-offs

- [Interrupted installation or cleanup] → Retain a checked registration key for retry. A wake-up needs an active plan.
- [The platform cannot replay missed events] → Explain the limitation before enrollment and keep local off available independently.
- [Self-update or profile selection changes] → Keep a stable launch target and pass the chosen profile explicitly.
