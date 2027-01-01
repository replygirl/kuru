# Verification

## 1. Conversation scope [critical]

- [x] 1.1 @regression (agent) Change the selected conversation with host approval enabled -> The regression first observed Auto on the retired session. It now verifies Explicit, a fresh empty history and disabled host approval on the new session.
- [x] 1.2 @e2e (agent) Exercise the same terminal before and after a conversation change -> The built PTY reproduced the stale host grant across /new before the fix and now passes with saved checkout guidance and a fresh session.

## 2. Hidden controls and queued submissions [critical]

- [x] 2.1 @regression (agent) Cover a confirmation or guidance editor with a live prompt and send input -> The view test first received a hidden /permissions confirm action. It now verifies that a covering prompt intercepts keys and a visible confirmation can resume.
- [x] 2.2 @regression (agent) Change the reviewer between local submission and admission -> The PTY initially observed a queued draft reaching a changed reviewer. It now checks a held first turn and a queued Jev draft across a provider change without any redirected review.
- [x] 2.3 @integration (agent) Run the terminal queue, permissions and documentation checks -> Focused terminal checks passed 54 unit, two CLI and 52 terminal cases. The opt-in fixture was excluded. Documentation, formatting and both host and Windows target lint passed locally. No live API calls.
