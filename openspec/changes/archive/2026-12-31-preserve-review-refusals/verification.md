# Verification

## 1. Provider contract [critical]

- [x] 1.1 @regression (agent) Send isolated ALLOW refusals through real loopback APIs -> Reproduced incorrect ALLOW decisions on both a Chat refusal delta and a terminal-only Responses refusal before the fix. Both tests now pass, including mixed content and a genuine ALLOW control for each protocol.
- [x] 1.2 @regression (agent) Compare normalized and genuinely different endpoints -> Reproduced the missing recipient on the official base ending in a slash. That base now resolves to the native choice reviewer, while a changed path fails.
- [x] 1.3 @integration (agent) Exercise the broader connector provider suite and lint -> The connector provider suite passed 181 tests with one live check ignored. The ordinary refusal conversation round trip, connector lint and formatting passed.
