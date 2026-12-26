# Design

## Context

Each interactive or headless Kuru turn has a single checked session driver. The gateway can reuse that driver without starting a terminal, passing a raw relay command to the shell or trusting project-supplied account data. The account book and delivery window are private operational state outside the per-project store.

## Goals / Non-Goals

Complete one installed path from a Telegram message to checked session work and back. Keep local grants, authority, hooks and authentication on the same routes as ordinary Kuru. Defer active-driver attachment, other connected platforms, speech and scheduled delivery. A held claim is a busy outcome until attachment can enforce exactly the same authority.

## Decisions

- Keep the Telegram connection independent of the current turn. Polling must remain available while an approver answers. A blocking request loop would be unable to receive its own pending answer. Bound in-flight work and state, make overload explicit and release handles on cancellation.
- [Telegram confirms updates](https://core.telegram.org/bots/api#getupdates) when the poll offset advances. Start at zero and return to zero after an empty page. Drop the offset if the clock moves backward or enough time has passed for the pending updates to expire. An old high offset could acknowledge unseen messages when [Telegram changes its numbering after a quiet week](https://core.telegram.org/bots/api#update).
- Rely on the service's long poll while nothing is outstanding. During a review the held message returns on every poll, so no request can wait for only the answer. Space those polls and let settlement, a closed question or a stop end the wait at once.
- Take the data and settings directories only from the local user selected at launch. Each user then has separate credentials, pairings, receiver locks and project stores without a second selection rule in the gateway.
- Resolve access under the short private operation lock. Do network and model work outside that lock. Revalidate the current target before dispatch, when accepting an answer and before sending a response. This keeps revocation available during a slow request.
- Reopen the exact directory and compare native identity and project scope. Reuse ordinary snapshot capture, persistent workspace review and checked session setup. An alias or changed manifest cannot be fixed by an unattended prompt. Use the guest permission constructor before any tool is created for a guest.
- Persist a fresh session binding before submitting work and a routing receipt before dispatch. Only the runtime journal can prove an exact completed turn. A process-local deduplicator would forget after a restart, while replaying an uncertain request could repeat a tool effect.
- Use an explicitly authorized direct room for approvals, even if a group requested work. Bind answers to the active question, current pairing and review authority. A caller's free text never generates a privileged instruction or durable grant.
- Keep delivery status and visible failures vocabulary-limited. A raw HTTP error could contain a bot token or payload. Use the current projected public answer, detached from the private event stream. Transfer only authorized media under existing size and format limits.

## Risks / Trade-offs

- A poll intake overlaps revocation or destination review → revalidate the durable target and suppress stale delivery.
- An answer never arrives → the operator can cancel the work. An unavailable or unauthorized reviewer cannot grant an ask.
- Provider discovery fails during a repeated delivery → check exact journal evidence before ordinary discovery without widening identity or admission rules.
- Process loss or a malformed response leaves delivery uncertain → leave a visible outcome and never repeat a possibly accepted action as a new turn.

## Operational surface

Start explicitly with the installed executable. A private lock identifies a live receiver. Inspection requires neither network nor project activation. Use the native token record or explicitly piped, bounded input for this invocation. No credential in an argument, environment variable or project. Deliver Ctrl+C in the Unix fixture from the live process owner before termination, with no exposed PID. Use the retained Windows process group for Ctrl+Break. The test build alone may route fake bot traffic to an isolated fixture.

## Integration contract

The [Telegram Bot API](https://core.telegram.org/bots/api) supplies the authenticated installation and event coordinates. The package owns protocol and destination checks. The app owns account state, launch and cancellation. The existing control host owns session admission and offers only allowed questions. Keep gateway credential handling separate from model authentication.

## Agent behavior

Preserve ordinary peer activation, response policy, spending and tool ownership. Channel input is literal submitted text, including command-looking strings. Only an explicit service command is consumed by the gateway. Run the existing deterministic safety corpus through the same channel admission boundary and compare private and public destinations.
