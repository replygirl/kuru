# Verification

## 1. Voice normalization [critical]

- [x] 1.1 @integration (agent) Feed deterministic voice container fixtures through the real decoder -> Seven direct decoder tests passed on macOS. Real WAV, Ogg Opus and MP3 streams normalized to the expected sample counts, mono values and order. Fractional conversion preserved a second of audio across 100 packets.
- [x] 1.2 @integration (agent) Feed invalid, mismatched and oversized input and exercise decoded bounds -> The same tests refused two Ogg tracks, every truncation of the final Ogg page, a corrupt packet, malformed or mismatched WAV input and both size bounds without exposing the private marker. Tests call only the local decoder.

## 2. Compatibility

- [x] 2.1 @regression (agent) Run speech and connector tests and check both lint targets and notices -> Four offline speech tests with the verified model, 40 subscription and diagnostic tests, both connector lint targets, documentation build and links, formatting and diff checks passed. Checked exact codec pins and packaged notices. Native Windows execution and Linux execution remain for CI. No live call.
