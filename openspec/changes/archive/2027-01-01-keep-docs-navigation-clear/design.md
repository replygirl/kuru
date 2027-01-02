# Design

## Context

The summary renders before the sidebar links. It also contains the only button for clearing all three selections, even though their state already belongs to the layout.

## Decisions

Keep state in the layout. Leave the native inline radio groups as the way to inspect and change selections. Offer a single text button in the document footer when a choice differs from the defaults.

## Operational surface

The change affects static VitePress output and controls in the browser. It adds no network requests, services, listeners, credentials or build dependencies.

## Risks / Trade-offs

Repeat the navigation tests in both browser engines to catch any loss of state or deep-link positioning when the sidebar markup changes.
