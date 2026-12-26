# Verification

## 1. Independent adapter operation [critical]

- [x] 1.1 @integration (agent) Exercise both connected transports and their checked result paths under loopback -> The Discord loopback checks exercised HTTP identification, Gateway heartbeats, private room checks, media limits and interrupted recovery. Telegram checks kept an unfinished delivery unconfirmed during a review.
- [x] 1.2 @e2e (agent) Start two synthetic accounts under one native receiver, reject one and send a message through the other, then interrupt -> The native receiver fixture ran a rejected Telegram account beside Discord. Status reported the two states independently while the Discord sender received a public reply. Interruption released both entries.
- [x] 1.3 @e2e (agent) Start one named adapter with a piped synthetic credential and check status -> The same native fixture restarted with only a piped synthetic Discord token. It checked the exclusion status of Telegram and released the receiver on interrupt. Each launch has a fresh loopback listener so a late reconnect from the first process cannot reach the second fixture.

## 2. Authorized Discord use [critical]

- [x] 2.1 @e2e (agent) Try unknown direct and enabled-group senders and unaddressed traffic before checking a permitted message -> The disabled group, unaddressed text and unpaired accounts produced no bound sessions or provider requests. A sender in the enabled group received only a pairing code. The fixture scanned output for private canaries.
- [x] 2.2 @e2e (agent) Exercise an actual local pairing, a direct tool decision and a public reply, then redeliver after restart -> The native fixture paired two direct accounts and observed one permitted file write after authorization. Redelivery after restart recovered the public result with no new provider calls. The rewritten file stayed untouched and the exported direct session contained one Discord turn.
- [x] 2.3 @integration (agent) Exercise a revoked reviewer or a disconnect on a silent socket -> Revoking the only approver with a real group question open caused a denial on a quiet socket. No further inbound event or second file write was needed.
- [x] 2.4 @regression (agent) Repeat adjacent Telegram session and review tests, check the CLI, docs and scoped static gates -> On macOS, 10 receiver and CLI help checks, 11 native administration, PTY and receiver cases, and 13 transport checks passed. Scoped formatting and host Clippy with warnings denied passed, as did repository invariants, docs formatting, lint, the built site and link checks. Native Linux, Windows and credential backend checks plus coverage remain with CI. All platform traffic was synthetic and local.
