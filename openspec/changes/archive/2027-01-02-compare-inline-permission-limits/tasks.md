# Tasks

## 1. Compare instructions for possible restrictions

- [x] 1.1 In review/trials/prompts.rs and trials/tests.rs, select shared trials by the request alone. Check case, punctuation, contractions, whole words, quoted text and untrusted tool data.
- [x] 1.2 Verify changed and unchanged requests in permissions/local/tests/trials.rs and the batch and decisions fixtures, including full denominators with few fresh requests.
- [x] 1.3 Record the local comparison of actual reviewer frames, including literal text with and without permission to write. Run connector checks before proposing a hosted comparison. The archive commit follows this one.

## Evidence

- Observed the request-only test fail with the previous guidance selector. The new test covers quoted and punctuated text, contractions, case and whole words. The provider and local frames, odd-sized comparisons, timeout and billing tests all passed. Connector lint passed, with 816 ordinary tests passing and nine opt-in tests skipped by the general suite.
- Ran the opt-in local trials through development and the separate guidance diagnostic with the pinned CPU model. The 18 eligible proposals and 36 guidance requests have no matching words in the request. All four challengers reused all controls on those panels. Results stayed at 16 and 21 correct respectively. This provides evidence of parity on unchanged inputs only.
- Separately tested 16 literal file writes, each with permission, confirmation required and a prohibition. Every request contained negation in the requested file content. The shared compact text reproduced the installed model's 23 correct decisions, 11 valid approvals and 10 mistaken approvals across all 48. Each other draft lost valid approvals or introduced new mistaken approvals. Only the compact version is proposed for a hosted comparison.
- Hosted testing requires main. The comparison remains closed to both confirmation bands. No ordinary reviewer code changes.
