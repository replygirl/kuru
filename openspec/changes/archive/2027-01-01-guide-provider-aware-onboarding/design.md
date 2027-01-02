# Design

## Context

VitePress renders the product guides, local search and static HTML. The documentation exporter consumes Markdown and release notes read selected guide sources directly. The installation picker currently finds the first code block after each heading at run time. The landing page has its own layout, while guide pages already have an outline, artwork and navigation.

## Goals / Non-Goals

Preserve that publishing path and the existing responsive theme. Limit browser state to known example choices. The site never asks for keys, executes commands, configures Kuru or changes how providers work.

## Decisions

- Keep the first-conversation URL and link the short walkthrough to Everyday use. A second quickstart would leave two competing starting points and weaken existing inbound links.
- Author labeled alternatives and code fences in Markdown. Reuse installation content with explicit includes. Choosing the first code block by document order would let an unrelated edit silently change a copy target. Rely on VitePress for highlighting and copy behavior.
- Keep each dimension independent, scoped to the current browser tab. Apply recognized deep links and support resetting to defaults. A combined wizard would multiply the number of variants and make optional scope selection feel required.
- Place the summary beside existing guide navigation where there is room and keep smaller views compact. Replacing the site's navigation or graphics with a second layout would duplicate its search, responsive and accessibility behavior.
- Keep task-specific provider limitations and local fixtures explicit. Mechanical substitution in protocol, privacy or package examples could initiate a live request where the reader expects a test.

## Operational surface

The static VitePress build still runs with the docs package's pinned Node and npm versions and the existing project base. Visitors interact with radio groups, links and copy buttons in the browser. They need no credentials to read any path. The site makes no requests to providers. There is no new service, listener, deployment job, secret or supported platform. Preview and validation use local build output. Release remains the only publication path.

## Risks / Trade-offs

- [Hydration and storage failures] → Render the content on the server, enhance after mount and preserve in-memory selection when storage is unavailable.
- [Stale examples] → Test representative commands, saved paths, static alternatives and retained anchors in the docs checks. Exercise cross-page selection and copy in a production preview.
- [Deep links hidden by filtering] → Keep full installer and provider references outside the switchers and retain old section targets when moving text.
