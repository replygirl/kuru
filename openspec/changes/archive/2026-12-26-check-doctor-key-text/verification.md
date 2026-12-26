# Verification

## 1. Selected key status [critical]

- [x] 1.1 @regression (agent) Run local doctor and auth as isolated children with unusable synthetic keys -> Before the fix both `openai_auth` tests matching `doctor_and_auth_` reproduced exit 0 instead of 3 for a whitespace-only Responses key and invalid Unicode on Messages. Both now pass, including empty text and embedded newline checks. Human and JSON reports give the route remedy without exposing a name or sentinel. Blank keys produce `api_key_available` false. Invalid encoding and header text preserve bounded `auth` errors. No child created its data directory.
- [x] 1.2 @e2e (agent) Exercise real local account status, valid and inactive selections and workspace approval -> The macOS PTY checked `/auth` before and after synthetic logout. Four trust cases covered unreadable unapproved input, inactive credentials, selected-only routing and a keyless endpoint. The loopback `online_doctor_skips_unapproved_routes_and_expired_grants` fixture verified that a blank selected key skips the catalog while the independent update check completes. Connector status and authorization both rejected a blank supplied key without creating state.

## 2. Guidance

- [x] 2.1 @integration (agent) Build and check the status guidance -> `mise run docs:check` passed formatting, lint, site generation, content, local links and anchors. Checked the generated authentication, troubleshooting, commands and FAQ HTML and the doctor condition and exit guide test.

## Local scope

Fourteen selected host cases passed across the `kuru` and `kuru-connectors` libraries and the `doctor`, `openai_auth`, `terminal` and `trust` suites. Scoped rustfmt and `git diff --check` passed. Clippy with warnings denied passed for both libraries and both affected CLI test targets on the host and for `x86_64-pc-windows-msvc`. Native Windows execution, the broader workspace and live accounts were outside this focused check.
