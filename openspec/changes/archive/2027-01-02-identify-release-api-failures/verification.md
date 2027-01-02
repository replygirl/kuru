# Verification

## 1. Identify rejected operations [critical]

- [x] 1.1 @regression (agent) return HTTP 403 separately for GitHub tag, release and asset operations through the real publish client on loopback -> the unmodified client failed the new test on GET git/ref/tags/v0.1.0 with only the generic 403 advice. After the fix all eight separate denials identified the rejected operation and 403 Forbidden, with no subsequent request.
- [x] 1.2 @integration (agent) exercise error redaction and the existing release recovery tests -> 84 active release-contract tests passed, including the interrupted publication and expected-head recovery cases. The denial diagnostics omitted the private server marker and token. A failed TLS handshake on a redirected loopback checksum download omitted the signed query from the full debug error.
- [x] 1.3 @manual (agent) inspect the rendered maintainer errors and operator guidance against the recorded failure -> reviewed the operation names and status against the [original job](https://github.com/replygirl/kuru/actions/runs/53204033810/job/164815781233). Its log identifies GitHub publication. The original request remains unknown. The recovery guide separates that failure from npm trusted publishing.

## 2. Maintain delivery contracts

- [x] 2.1 @integration (agent) run delivery lint, formatting and documentation checks -> delivery Clippy, format:code, lint:tooling, docs:check, strict change validation and cospec:managed:check all passed. No production write or live release was attempted.
