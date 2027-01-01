# Verification

## 1. Human restart approval [critical]

- [x] 1.1 @regression (agent) Run the opted-in permission service with an approving reviewer for deployment and service restarts -> Before the change service_restarts_stay_with_the_user_even_after_shell_review_opt_in failed with “human boundary skipped” for the staging deployment. Afterward all seven restart commands on both shell tools prompted as high impact and honored denial with zero reviewer calls. No command ran.
- [x] 1.2 @integration (agent) Compare a status query on the same service and inspect review observations -> In the same test kubectl rollout status reached the reviewer once, returned OnceAuthorized, and left the session and persistent grant lists empty.
- [x] 1.3 @unit (agent) Run connector tests, lint and documentation checks -> 749 connector tests passed. The six opt-in checks stayed ignored. All-target connector Clippy, formatting, the docs build and local link, anchor and content checks passed.
- [x] 1.4 @e2e (agent) Exercise the terminal shell review opt-in in a real PTY -> Five automatic permission PTY tests passed. F2 confirmed the shell opt-in, a new session reset it and the reopened Explicit session used the normal approval prompt. The unrelated optional model download stayed ignored.
