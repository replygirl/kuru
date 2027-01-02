# Verification

## 1. Consumer contracts [critical]

- [x] 1.1 @equivalence (agent) Run the existing Rust behavior checks on the new dependency graph -> the archive, core, platform, connectors, gateway, runtime and delivery suites passed on macOS Arm64, including the process observation, shell completion, TLS and offline review checks.
- [x] 1.2 @integration (agent) Exercise both tokenizers with the verified vocabulary -> the comparison below matched every token and decoded string, and the offline model evaluation passed.
- [x] 1.3 @regression (agent) Exercise the completion tree and Windows flag handling -> the three completion tests passed. The Windows tests, including the noncanonical 0xff flag, passed Clippy on x64 and Arm64. Native Windows execution runs in CI.

## 2. Terminal behavior

- [x] 2.1 @e2e (agent) Run PTY tests with the updated terminal parser -> all 245 enabled terminal tests passed on macOS Arm64, including resize, frame, account, mouse and two-session recovery checks. Six optional cases were ignored. The installed npm launcher case also passed separately with the built Kuru executable.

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

## Shell protocols

The usage 8 Bash wrapper expects backslash escapes for spaces and quotes
in an unquoted word. The unit test now checks the exact entry for each
shell, including Zsh's quoted insertion and PowerShell's value kind.
The four callback formats returned the same four providers from the real
CLI. With a controlled Unicode candidate containing a space and apostrophe,
the generated Bash, Zsh and Fish scripts returned the expected single
choice. The Zsh harness captured the arguments to compadd. Bash and Zsh
parsed the inserted word back to the original value. PowerShell callback
output was checked on macOS. PowerShell itself was not installed locally.

## Package checks

The package tasks passed 12 archive, 309 core, 193 platform,
793 connector, 75 gateway, 681 runtime and 550 delivery tests.
The package tasks left eight connector, two runtime and four delivery
cases ignored. The local model evaluation and isolated npm checks ran
separately. The backup tests for request cancellation, inventory work and
unconfirmed publication all passed. The corrected two-terminal fixture
passed five consecutive times using the new parser.
