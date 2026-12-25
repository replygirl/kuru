# Verification

## 1. Route authority [critical]

- [x] 1.1 @integration (agent) exercise real layered configuration, public schema and saved approvals across changed and unchanged routes -> Six focused core compatibility, real layered trust and schema cases passed. Seven connector permission cases passed, including rejection of a saved whole-alias grant under a new environment reference, a checked legacy route digest and refusal of changed route context.

## 2. Protocol and permission [critical]

- [x] 2.1 @integration (agent) capture actual HTTP cards, headers and messages across compatible and incompatible aliases, authentication refusal, redirects, reflected values and mixed content -> All 16 filtered connector and permission tests passed, including real HTTP checks of anonymous card and alias-only credential use, unsupported and mismatched interfaces, API key plus bearer combinations with either required field missing, refusal of redirects on both legs, non-text omissions, unsafe peer diagnostics and token reflection.
- [x] 2.2 @runtime (agent) drive admitted and refused outbound calls, cancellation, replay and failing ingress turns -> All 24 filtered runtime cases passed against temporary memory and local peers. Denied aliases had no requests, incompatible cards had only a public GET, allowed aliases had a GET then POST, and cancellation and reuse retained the dispatch boundary. Failing inbound turns did not expose the provider diagnostic.

## 3. Native exchange [critical]

- [x] 3.1 @e2e (agent) run native Kuru with isolated stores, a fake local bearer and scripted local inference -> Both focused native macOS server fixtures passed. A separate Kuru outbound CLI and receiving Kuru process used independent projects, local scripted inference, a dedicated fake field and real managed stores. The receiving part answered through its exact alias card, while missing and wrong values produced unauthorized tool results. Sender receipts, model continuations, diagnostic ring, journal and session exports contained no fake credential.
- [x] 3.2 @regression (agent) check docs, formatting, schema, static quality, strict specs and managed artifacts -> Focused recheck passed all 48 core, connector, runtime and native macOS scenarios. Ran cargo fmt, core, connector, runtime and TUI typechecks and Clippy, including the three Windows-target packages. Docs site formatting, build, links and content checks passed. Native Windows and Linux remain for CI. Live accounts, the full workspace suite and duplicate coverage were excluded from this isolated stage.
