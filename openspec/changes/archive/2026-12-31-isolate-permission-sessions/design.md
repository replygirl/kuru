# Design

## Context

The terminal outlives a conversation. The active tool decision and permissions panel share a key handler. A local ticket can also wait for the driver while the user changes settings.

## Goals / Non-Goals

Preserve checkout choices and ordinary drafting, scope review to the selected conversation, and keep recipients attached to local submissions. Keep the wire format and permission policy unchanged.

## Decisions

- On a changed conversation ID retire the old reviewer session into Explicit. Open a fresh one from the saved preferences without shell consent. Clearing the history alone would leave prior handles active.
- While a tool decision covers the panel consume unhandled keys before they reach the panel. Reuse the existing completed-frame guard.
- Record the selected recipient with each eligible local ticket and consume that selection before draining the receipt. Check against live settings when authorizing. Resolving a recipient for the first time after waiting on the harness lock could silently reroute a request.

## Operational surface

Use the existing rich and plain permission controls. No new command, service or stored setting. A lost ticket or changed recipient keeps the ordinary approval path.

## Risks / Trade-offs

An extra prompt may follow a recipient change. A preference edit must never send an already submitted request to a new service.
