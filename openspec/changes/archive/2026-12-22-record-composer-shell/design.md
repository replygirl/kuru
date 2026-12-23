# Design

## Context

The interactive input loop can receive commands from keys, queued drafts and programmatic actions. The runtime records prompt turns in a checked public chain with immutable settled nodes. A direct command shares no actor tool call or pending turn with that chain.

## Goals / Non-Goals

Keep the existing policy, shell and context paths authoritative. Exclude background shells, interactive subprocesses, new settings, command-file interpolation and additional escape forms.

## Decisions

- Identify a direct draft before routing, using explicit idle submission as the admission boundary. Parsing the final routed prompt would give generated content shell authority.
- The native Windows console delivers a pasted return as Enter. Keep it in the draft and require F9 with a visible hint for shell submission. On Unix, bracketed paste inserts literal text and a separate Enter submits.
- Pass the existing permission sender and driver lifetime to the shared direct ToolHost operation. Drop the pending dispatch on cancellation and wait for owned cleanup without closing the reusable host. A second launcher would duplicate policy, expiry and platform behavior.
- Build the user entry once from filtered bounded fields. A typed settled evidence node can use existing row storage and predecessor traversal. Encoding it as a fake answer would create a false speaker and turn. Using only a display notice would lose the next prompt and fork.
- Extend the typed checkpoint contract and protocol snapshot. An unknown record must fail closed. No new tables, raw-output cache or retry path are needed.

## Operational surface

This feature adds interactive process authority only after the existing check. Successful execution can change external state even if later storage fails. Preserve cancellation and uncertain cleanup reports and never retry an operation automatically. Explicitly document closed input, finite environment, user-controlled process authority and partial secret recognition.

## Integration contract

Use one distinct evidence ID and the current checked generation per operation. Publish its raw transcript row containing filtered user text together with the public node. Keep the operation inside the local service's existing driver claim, transaction and durable outcome checks. Refresh the wire snapshot and compatible peer floor. The next prompt reads the ordinary public window, including a first prompt following a shell command.

## Risks / Trade-offs

- [Secret disclosure] → Filter command and streams before presentation or storage, keep raw submissions out of prompt recall, and exercise fake secrets from both sources.
- [Ambiguous cancellation] → Keep the native hold through settlement and report unconfirmed cleanup. Do not launch again when the user retries ordinary model work.
- [Mislabelled history] → Require a single user entry, completed settlement, no speaker and no terminal answer. Check repeated identical evidence through resume and fork.
