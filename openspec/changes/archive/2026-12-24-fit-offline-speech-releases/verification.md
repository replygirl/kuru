# Verification

## 1. Installation [critical]

- [x] 1.1 @regression (agent) Package an explicit speech-enabled release with the existing expanded byte limit -> macOS Arm64 rejected the original 146,111,392-byte image against 134,217,728 bytes expanded. The 118,794,944-byte replacement produced an 85,478,205-byte archive and passed all nine local release acceptance cases with the same bound.
- [x] 1.2 @runtime (agent) Use the explicit installed binary for offline speech and memory after installation and self-update -> Direct installation and self-update both verified the offline speech engines, license notices and a persisted conversation on bundled Dolt 2.3.5. No microphone or live provider was used.

## 2. Build inputs

- [x] 2.1 @integration (agent) Build with the committed release settings, check compiler output and run documentation checks -> Two offline release builds matched SHA-256 196124a6c80f343a408f867a692bdbf8fac8117b178299a952261722eb0c3a8a. Cargo selected all overrides and docs build, content, anchors and links passed. Existing test-support dead-code warnings remain separate. Across 96 startup probes comparing the former settings and the smaller executable, every probe completed. Six alternating pairs gave median cold reopens of 818 and 841 ms respectively under variable host load, with warm reopens of 868 and 834 ms. A further 32 probes with an alternate memory-only optimization showed no consistent gain for the 3.48 MB cost. Retained the smaller profile. Other targets require native packaging checks.
