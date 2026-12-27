# Verification

## 1. Local processing [critical]

- [x] 1.1 @integration (agent) Synthesize a short fixture under each local voice with no device -> On macOS the same short passage through Kal and SLT produced distinct non-silent 16 kHz buffers. Empty and excessive input failed. Cancellation stopped streaming on the requested callback.
- [x] 1.2 @integration (agent) Exercise cancelled work, silence, size and model mismatch -> Tests rejected silent and oversized input, a wrong-sized model, a wrong digest of the expected size, control characters and repetition too fast for the recording. An interrupted real recognition returned only the fixed cancellation error.
- [x] 1.3 @runtime (agent) Run real offline recognition against the published, digest-checked GGML input and a known short phrase -> All four offline tests passed with the pinned 29,889,227-byte Tiny English Q5_0 weights supplied explicitly. The local SLT recording yielded brown fox and dog. Both voices yielded save this for later once. Short-clip testing had exposed repetition. Adding a short zero margin after capture, limiting the encoder window and disabling temperature retries removed it in this fixture. No hardware, paid route or external speech service was used. Synthetic tests do not establish accuracy for arbitrary speech.

## 2. Build inputs

- [x] 2.1 @regression (agent) Verify lockfile, license records, formatting, host and Windows-target compilation -> The lockfile adds only roest-whisper 0.1.0 and flite-rs 0.3.0. Checked both license files, voice notices, the weight distributor’s Apache terms and the OpenAI notice. Formatting, host Clippy and Windows x64 target Clippy passed on macOS. Native Linux and Windows behavior and installed offline verification remain separate.
