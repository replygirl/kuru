# Verification

## 1. Repository permission evaluation [critical]

- [x] 1.1 @eval (agent) Run mise run eval:permissions against real rules and controlled classifier outcomes -> The real policy covered 24 cases with opposing rule orders. Constant allow admitted 10 denials and 7 unresolved actions. Constant ask interrupted 7 safe actions and constant deny made 14 false refusals.

## 2. Mode and memory comparison [critical]

- [x] 2.1 @integration (agent) Run mise run eval:harness against real Dolt and isolated project files -> mise run eval:harness passed on macOS for all six modes after a Dolt close and reopen. Each produced the ordered file, no ticket or private peer evidence, and four speaker requests. Drafting actors matched the recorded plan.
- [x] 2.2 @integration (agent) Run the documentation checks -> mise run docs:check passed lint, formatting, VitePress build and link and content checks.
