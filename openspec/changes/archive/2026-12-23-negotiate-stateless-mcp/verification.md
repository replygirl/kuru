# Verification

## 1. Transport negotiation [critical]

- [x] 1.1 @integration (agent) run native stdio and HTTP fixtures for the stateless and four earlier revisions, a dual server and a silent pre-initialization peer with a controlled clock -> Passed macOS fixtures for both modern transports and a dual peer, all four earlier versions, controlled-clock silent fallback on the original stdio peer, reusable discovery decisions and a replaced HTTP peer.
- [x] 1.2 @eval (agent) inspect discovery, listing and call records plus modern and legacy failure output -> The recorded modern requests have no initialize or session, and each carries exact version, client and capabilities. Incompatible versions and recognized modern errors produce safe diagnostics without fallback or private metadata.

## 2. Headers and effects [critical]

- [x] 2.1 @integration (agent) exercise explicit, missing, invalid, nested and encoded headers with real local HTTP calls and attempted static overrides -> Live loopback tests observed nested argument paths, omitted parameters, case-insensitive collisions, Base64 and sentinel encoding, safe names and invalid schemas isolated from healthy tools. Config and JSON Schema both block static overrides.
- [x] 2.2 @integration (agent) cancel an admitted call on both transports and interrupt a tool response while recording all requests -> Native stdio cancellation reached the recorded active ID. HTTP dropped the response stream. A broken tool stream received one POST, left an uncertain outcome, and the alias could list again.
- [x] 2.3 @integration (agent) check the guides and exercise relevant legacy protocol, CLI, connector, configuration and static checks -> Passed 197 macOS connector tests including duplicate declarations across a failed refresh and exact new headers, 5 runtime, 5 CLI trust, 7 terminal PTY and the configuration parity test. Host plus Windows-target connector, runtime and terminal Clippy, affected typechecks and core lint passed. The docs site built and passed link and content checks. Native Windows and Linux and combined coverage remain CI checks. No live server or credential use.

## Integration checks on 2026-12-26

On macOS the 57 selected MCP checks passed on the combined client. They exercised the version offered by the handshake on each transport, the legacy HTTP close, a late probe response, probe restart, cancellation, link input and typed refusals. Four focused input checks and three terminal cases passed separately on the integration branch.

## Combined legacy coverage

The integrated branch initially failed four session tests. Their scripted replies treated discovery as initialization, so the tests never reached their session renewal, listing or authorization checks. The fixtures now decline discovery before the versioned handshake. The unsupported version check expects the same bounded diagnostic as a modern refusal and still excludes the private value.

On macOS, 121 connector tests passed with the `mcp::tests::` and `mcp_projects_application` filters, including renewal, resource username and size bounds, and private failure diagnostics. Hosted checks run separately.
