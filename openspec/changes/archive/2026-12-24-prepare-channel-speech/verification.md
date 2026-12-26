# Verification

## 1. Complete local output [critical]

- [x] 1.1 @integration (agent) Synthesize multiple passages and decode the combined recording -> Both passages synthesized through the bundled Flite engine. Decoding the resulting single WAV reproduced every sample in order. A separate boundary fixture returned exactly 8 MiB with the header included.
- [x] 1.2 @unit (agent) Cancel after progress, submit blank text and check a size overrun at the header boundary -> In-flight cancellation on the fifth poll, blank and oversized text, a silent buffer and one sample beyond the total limit all returned errors. The attachment path returns data only on complete success.

## 2. Terminal playback

- [x] 2.1 @regression (agent) Exercise long words, Unicode and blank input with the shared splitter and compile the terminal consumer -> The shared splitter retained all non-space characters, including unbroken multibyte input, and produced no blank passages. Thirteen connector speech tests passed on macOS. The separate real recording fixture was ignored in this filtered run. Host Clippy passed across all targets and features for the connector and terminal.
