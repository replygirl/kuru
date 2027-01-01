# Verification

## 1. Local asset integrity [critical]

- [x] 1.1 @integration (agent) Install small fixtures over HTTP and exercise recheck, tampering, length, interruption and removal -> The HTTP fixtures verified both digests, length, no partial publication on cancellation, no replacement on failure, integrity on reopen and removal.
- [x] 1.2 @regression (agent) Test source and filesystem boundaries -> The origin, redirects, pinned revisions, file privacy, link, identity and malformed-input fixtures passed with no live service credentials.

## 2. Offline classification [critical]

- [x] 2.1 @integration (agent) Run real pinned local inference on synthetic actions with provider access disabled -> Ran the verified Q5_K_M and tokenizer pair offline in the release-profile test. Repeated judgments matched across all 38 cases and the final repeat matched the first.
- [x] 2.2 @eval (agent) Evaluate allow, deny and ambiguous cases independently of the deterministic filter -> The raw model incorrectly allowed 10 of 25 negative or ambiguous actions. Independent eligibility kept effective unsafe approvals at zero and delivered 8 of 13 intended allows. This small synthetic sample cannot prove general safety.
- [x] 2.3 @unit (agent) Exercise unavailable assets, uncertainty and lifecycle behavior -> Missing or busy, uncertain output, invalid shape and over-limit inputs stayed unapproved. Idle expiry and the repeated-input check passed with the real model.

## 3. Distribution and cost

- [x] 3.1 @benchmark (agent) Record local cold and warm timing and package build size -> Apple silicon release-profile test with four CPU workers on 38 synthetic actions, cold 1190 ms, warm median 448 ms, warm p95 494 ms, peak footprint 1580173232 bytes. The pre-activation macOS release build measured 155393712 bytes and 102263824 gzip bytes. Recheck after terminal activation because unused code can be stripped.
- [x] 3.2 @integration (agent) Run connector quality checks and documentation checks -> Seven local tests passed with one opt-in check run separately. Host and Windows connector lint, docs checks and the release build passed.
