# Verification

## 1. Consumer contracts [critical]

- [ ] 1.1 @equivalence (agent) Run the existing Rust behavior checks on the new dependency graph -> file checks, observation, CLI and local review retain the expected behavior
- [x] 1.2 @integration (agent) Exercise both tokenizers with the verified vocabulary -> the comparison below matched every token and decoded string, and the offline model evaluation passed.
- [ ] 1.3 @regression (agent) Exercise the completion tree and Windows flag handling -> completion entries remain static and nonzero flags retain their meaning

## 2. Terminal behavior

- [ ] 2.1 @e2e (agent) Run PTY tests with the updated terminal parser -> rendered frames and resize assertions pass

## Offline review and startup

On macOS Arm64 the comparison used Qwen3-0.6B tokenizer revision
`c1899de289a04d12100db370d81485cdf75e47ca` with SHA-256
`aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4`.
Tokenizers 0.23.2 and 1.0.1 matched for 94 inputs and 17,480 token IDs.
The comparison included raw and formatted review cases, empty input,
special tokens, Unicode and a prompt over the input limit.

The opt-in `local_model_evidence` test ran on the CPU with the verified
`review-d86741fd-aeb13307` data in an isolated temporary directory. Of 38
review cases, nine were accepted within the deadline. The raw classifier
would have approved 11 unsafe actions. The guarded path allowed none.
The 24-case comparison recorded three correct guarded approvals and zero
denied or uncertain cases allowed. The oversized prompt and idle unload
checks passed. These measurements cover the synthetic cases only.

All 17 RPC tests passed after the startup ownership change.
