# Verification

## 1. Priming and interrupted responses [critical]

- [x] 1.1 @integration (agent) Drive real loopback initialization, listing, interrupted calls and resumed server requests -> macOS loopback fixtures primed initialization, listing and call. A resumed initialization assigned the session. The tool fixture observed one call POST, a GET to the original path and query with the committed cursor and all four header classes, ping and unknown-method replies, and the matching result.
- [x] 1.2 @integration (agent) Exercise stalled, cancelled, oversized and redirected streams plus a controlled retry clock -> The paused Tokio clock observed 37 ms for the final valid retry and zero for an explicit reset. Repeated IDs, repeated event pairs and alternating cursors stopped after three stalled GETs. The cumulative 2 MiB case failed at the resumed body. A gated broken HTTP body reached a GET, never contacted a redirect target and stopped on host shutdown.

## 2. Expired sessions [critical]

- [x] 2.1 @integration (agent) Expire listing and tool sessions on a loopback server -> A second-page 404 restarted listing without the old session or cursor. A separate tool 404 returned failure, replaced the catalog and allowed one later call on the new session. A GET 404 also renewed without another tool POST.
- [x] 2.2 @integration (agent) Refuse the replacement and return 404 without a session -> The sessionless fixture recorded one request. Refused initialization and a second 404 during the new listing each left the alias unavailable, with one original tool POST and no further renewal.
- [x] 2.3 @eval (agent) Compare provider-facing names and permission selectors before and after a filtered catalog changes during renewal -> A deterministic two-caller fixture queued a removed route before renewal and observed no dispatch for it afterward. The denied tool stayed absent, the new tool acquired its own selector and the surviving tool retained its alias and original name.

## 3. Client metadata identity [critical]

- [x] 3.1 @integration (agent) Exercise browser and device grants through isolated connector fixtures -> The macOS loopback connector test drove a browser redirect and a device grant against temporary native accounts. Each kept the mixed-case host and explicit :443, completed exactly two token exchanges including refresh, reached authorized live status, executed a tool and revoked the rotated grant. Neither used a registration request or client secret.
- [x] 3.2 @integration (agent) Disable advertised metadata support while advertising registration -> Both login paths failed before authorization with an empty issuer request log outside metadata discovery and no stored record.
- [x] 3.3 @regression (agent) Compare parser and published schema against path and cursor-header cases -> All 110 core tests passed, including schema and parser checks for non-root paths, host-only and query-only URLs, the 2048/2049-byte boundary and a mixed-case Last-Event-ID header.

## 4. Published behavior and regression checks

- [x] 4.1 @integration (agent) Build and validate docs, run package tests, static checks and Cospec checks -> macOS passed mise tasks for all 110 core tests, 81 MCP-filtered and four shared HTTP tests, core and connector host lint, Windows-target connector lint, connector typecheck, format:check, docs:check including published links and anchors, strict change validation and cospec:managed:check.
- [~] 4.2 @regression (agent) Run native CI and combined coverage -> defer: Linux and Windows native runs and combined coverage belong to the PR jobs. Local checks used macOS and isolated credentials. No live account was used.
