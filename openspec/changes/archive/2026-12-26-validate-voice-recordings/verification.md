# Verification

## 1. Recording integrity [critical]

- [x] 1.1 @regression (agent) Corrupt and remove an interior page in a multi-page Ogg recording -> each changed recording fails without partial output and the original has its full sample count
- [x] 1.2 @regression (agent) Decode a variable-rate unindexed MP3 and versions with broken frame boundaries -> all valid samples survive and a partial or skipped frame fails
- [x] 1.3 @regression (agent) Supply WebM with finite and unknown Segment and Cluster sizes, then truncate a block -> complete recordings succeed at the exact sample count and truncation fails
- [x] 1.4 @integration (agent) Include repeated WebM seek entries on one metadata element and inspect the selected media source -> the format has no seeking and the expected audio decodes without following the references
- [x] 1.5 @integration (agent) Decode synthetic AAC in MP4 with the movie index behind the data and run the complete decoder test group -> the five documented formats reach their real codecs and existing limits hold

## 2. Compatibility

- [x] 2.1 @integration (agent) Run scoped connector host and Windows Clippy plus host type checking and static checks -> no new warnings or dependency changes and documentation checks pass

## Evidence

macOS arm64, `mise exec -- cargo test --locked -p kuru-connectors --all-features --lib speech::decode::` with synthetic in-memory data only.

- Before the fix, 8 passed and 5 failed. Corrupt or absent interior Ogg pages returned partial audio, the variable-rate MP3 yielded 14,629 of 35,109 expected samples, a truncated MP3 was accepted and complete live WebM failed. Fixed-size WebM and AAC with a trailing MP4 movie index worked.
- After the fix, all 13 passed. Three additional cases brought the final result to 16 passes. The variable-rate and indexed tagged MP3 cases kept their complete sample counts. Ogg corruption and sequence loss, a truncated MP3 and a damaged interior MPEG frame all failed closed.
- Two complete Opus frames produced 640 samples in both finite and streaming WebM, including a laced block group. A cut inside the last block, an incomplete group and duplicate blocks failed. A fixture with 16 seek entries referencing the same metadata decoded once on a verified non-seekable stream. This verifies the reader cannot follow the index, without a high-memory stress test.
- AAC in MP4 with the index after the data produced 2,048 samples. The prior WAV limits, mono samples and fractional rate conversion passed. No actual attachment, account, system device, external decoder or channel was used.

For the locked `kuru-connectors` package, host and Windows x64 MSVC Clippy with all features, all targets and warnings denied passed, as did host type checking. Windows used the repository's compile-only C tools. `mise run lint:tooling ::: format:code ::: docs:check ::: cospec:managed:check` passed. Linux and Windows runtime coverage remains for native CI.
