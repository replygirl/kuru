# Verification

## 1. Source completeness [critical]

- [x] 1.1 @regression (agent) Submit large committed guides through the pinned client to the loopback provider -> Two guides over 100,000 combined bytes exposed the missing framework section on the old branch. Both full pages, both source paths with SHA and the last short guide reached the first native request after the change.
- [x] 1.2 @integration (agent) Exercise the input budget at the boundary and one byte over, with the existing generated Markdown fixtures -> The old bound rejected the boundary fixture. The aggregate context now accepts 524,288 UTF-8 bytes and rejects one more. Generated Markdown still passes at 100,000 bytes and fails at 100,001.
- [x] 1.3 @runtime (agent) Replay the real 220-commit range locally using a synthetic provider -> At 8bda43524 the complete 220-commit range plus this fix selected v0.12.0 as its base. All six complete guides, paths and exact SHA reached the first request. Context measured 219,416 bytes. The loopback provider recorded 254,523 and 288,597 bytes across two requests. No live inference or publication.
- [x] 1.4 @integration (agent) Verify the 1.12.0 package lock and model selection -> Installed the exact locked 1.12.0 client with mise 2026.9.18. Verified all five archive URLs, asset IDs, SHA-256 digests and GitHub attestations against upstream release.yml at tag commit 251de6016ff2f5ab31eb08b84192eaada12e79fa. The unconfigured model, provider and URL resolved to claude-opus-5-6 and the native Messages protocol.
- [x] 1.5 @regression (agent) Exercise native Anthropic Messages across two turns with a fake key -> Both loopback turns used /v1/messages with a synthetic x-api-key. The second replayed the unchanged thinking signature and read_file block plus a matching tool_result. The workflow fixture checks the notes step's ANTHROPIC_API_KEY mapping to ANTHROPIC_API_KEY_COMMUNIQUE.

## 2. Repository checks

- [x] 2.1 @integration (agent) Run delivery, documentation, lint and Cospec checks -> The delivery suite passed 547 tests including all 15 notes and 42 workflow cases. Four native install, update and package fixtures require prepared release inputs or a second client and stayed opt-in. Delivery lint, format, tooling, docs build, link and content checks and strict Cospec validation passed. Live Anthropic use, publication and native install checks remain with the hosted release workflow.
