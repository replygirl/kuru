# Design

## Context

A transcript page travels backwards through the public chain. The structured session exporter already writes it to an owned spool and reads it in chronological order. A separate read can resolve an exact note at a committed revision. Human note inspection also includes records deliberately hidden from automatic recall.

## Goals / Non-Goals

Select public conversation text plus explicit ordinary notes on a single main revision. Allow a second pass over the private spool and a separate confirmation invocation. Keep network delivery, attachments, personal and parent stores, full project export, private traces and memory changes outside this command.

## Decisions

- Share the chronological spool and checked no-replacement publication code. Building a project export first could disclose future private record kinds and retain unrelated material. Hold a short read cut through capture and release it before publication.
- Resolve authorized identities and visibility at the selected session, then use an exact note lookup at the same revision. Resolve committed layout and digest coverage there. A page of recent notes could miss the requested record or admit hidden content after a concurrent change.
- Use UTC calendar dates and stable passage addresses. Keep the original chain order, including additions and late answers. Omit undated history only for date-restricted views and report what was left out.
- Render readable preview and HTML from the same attributed passages. Require the confirmation fingerprint to match the final selection, bytes and revision. A simple yes flag could publish a concurrent edit a person never saw.
- Use a static document with local print styles, escaped text and no active or remote resources. Avoid auto-generated session labels that could repeat an omitted passage.

## Risks / Trade-offs

- Hidden text copied into the wrong section → only explicit text and note projections can reach either renderer. Type-check speaker and note roles, reject stale or unavailable note choices, and leave opaque blocks out.
- Large histories → bound each read and stream output through private staging. Match every omission exactly before revealing a successful preview or publishing.
- Markup or terminal manipulation → render body text as literal words, neutralize unsafe display controls and quote each command argument for its platform.

## Integration contract

An exact note lookup under the existing checked message namespace binds the physical source to one retained revision. Exercise the private wire pin, empty and stale reads, sealed note storage, active coverage, individual relationship notes and candidate isolation. Existing owner inspection remains independent.

## Interaction

The first invocation previews the attributed prose, calendar selection and manifest. It ends with a complete confirmation command. Copying it after review creates one file. Repeating the preview with further omissions changes the confirmation. A stale confirmation, invalid selection or existing path leaves the destination untouched.

## Operational surface

The installed native CLI writes only local files under an explicitly selected destination directory. Kuru uses ordinary checked read access to the selected project, including existing protected-store controls when necessary. No new network listener, service, credential, browser dependency or provider transport is involved. The resulting HTML is portable plaintext and must be shared deliberately.
