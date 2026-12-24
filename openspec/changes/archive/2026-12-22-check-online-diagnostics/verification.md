# Verification

## 1. Read-only route observation [critical]

- [x] 1.1 @e2e (agent) launch the executable with both authorized loopback routes and both output formats -> The two online CLI fixtures passed on macOS. Both formats exercised each route and verified exact GET count, URI, bearer and subscription header separation for 200, 401, malformed 200 and 503. The 94 provider tests passed.
- [x] 1.2 @regression (agent) exercise plain doctor, unapproved repository authority and stale stored credentials -> Plain doctor made zero peer requests. An unapproved repository endpoint received none until explicit one-shot trust. Expired synthetic credentials yielded catalog_needs_refresh without a listing, and recursive comparisons of test state found unchanged names and bytes.

## 2. Host release observation [critical]

- [x] 2.1 @e2e (agent) serve current, newer, malformed and unreachable manifests -> The built CLI reported current, 999.0.0, malformed and unavailable test manifests independently of the provider. Update alone exited 0. Unverified-only results exited 2 and a rejected listing took precedence with 3. The empty data location stayed absent.
- [x] 2.2 @integration (agent) exercise slow progress, silence and response bounds -> Seven delivery notice tests passed, including individual bytes progressing past the prior wall budget and silence ending the same connection under controlled time. Manifest bounds, manager and version decisions passed.

## 3. Compatibility

- [x] 3.1 @regression (agent) run the offline diagnostics suite, guide coverage, lints, formatter and docs tasks -> All 10 macOS integration tests passed twice. The guide completeness test, newer-service CLI test, formatter, docs checks and host and Windows target lint for connectors, delivery and TUI passed.
- [~] 3.2 @runtime (agent) compare native platform results -> defer: Native Linux, Windows and instrumented coverage run in pull request CI. Network peers used synthetic credentials and isolated local TLS.
