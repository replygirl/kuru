# Verification

## 1. Recipient and output boundaries [critical]

- [x] 1.1 @regression (agent) Compare official, changed path, query, scheme, host and port spellings -> The equivalent host and default port test originally chose a configured completion model. Canonical official OpenAI and Anthropic endpoints now select the native reviewer, with distinct ports, paths, hosts, schemes and queries kept separate.
- [x] 1.2 @integration (agent) Exercise compatible and subscription wire bodies -> The original loopback request lacked max_output_tokens. The fixed transport sent 32, 128 and 256 on the respective passes. The subscription fixture verified absence of this parameter.
- [x] 1.3 @regression (agent) Run provider fixtures, lint and checks -> The provider suite passed all 183 offline tests with one live check ignored. Connector lint, formatting and docs checks passed including the refusal regression.
