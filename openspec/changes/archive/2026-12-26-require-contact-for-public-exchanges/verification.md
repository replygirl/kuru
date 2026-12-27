# Verification

## 1. Consent before public handoff [critical]

- [x] 1.1 @regression (agent) Run an exchange without consent through the real turn path on isolated memory and inspect every scripted request and charge -> Before the change, Desire and Reality both answered and the new test reported two requests instead of one. Afterward Desire answered alone with the no-reply label, one recorded invocation and seven fixture input tokens.
- [x] 1.2 @integration (agent) Ask for consent during a direct reply and exercise refusal, permission from another peer and permission from the intended recipient -> Declined and wrong-recipient grants each used exactly three requests including the explicit consultation and return to Desire. Acceptance from Reality alone allowed a fourth call. Every count matched persisted usage and input tokens. The tool-free invitation carried neither draft nor finished answer. The accepted exchange contained the finished answer and no private proposal. The next turn made just one request without a renewed grant.
- [x] 1.3 @integration (agent) Run the surrounding visibility, reservation, withdrawal and ordinary exchange cases -> The 15 focused runtime cases passed. Exchanges that require no consent had no invitation cue. Hidden peers and capacity limits still blocked the exchange. Earlier withdrawal still stopped delivery, and the existing no-reply, observer and replay cases passed.

## 2. Prompt version and guidance

- [x] 2.1 @integration (agent) Check the cue fingerprint and ordinary session and provenance cases -> The template membership and mutation cases passed, along with writer attribution, ordinary resume and the pinned composition guard. The shared prompt fingerprint changes independently of mode declarations. Three additional older-session cases passed for Polyvagal, IFS and a retained mailbox preference.
- [x] 2.2 @manual (agent) Compare the described no-reply outcome with scripted output and check both guides -> The two guides describe the retained first answer and named no-reply label. `mise run docs:check` passed the build, lint, formatting, links, anchors and content checks. Rust formatting, diff whitespace and managed-file checks passed.

Tests used local scripted requests and isolated Dolt. The initial red case established the unapproved handoff. The fixture now uses the existing consultation identity decoder to identify the recipient. No live provider, coverage or wider suite was necessary for this local dispatch check.
