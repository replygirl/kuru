# Verification

## 1. Stream boundary [critical]

- [x] 1.1 @integration (agent) Run native null capture and playback with interruption and reopen -> The explicit native null backend ran real input and output callbacks. A 641-sample capture stopped at its bound and playback finished. Dropping an active output and an active input allowed an immediate seven-sample reopen. No physical device was opened.
- [x] 1.2 @integration (agent) Feed irregular frames and excess samples to both callbacks -> Nonuniform input including an empty buffer and an overrun retained the exact five-sample prefix. Output crossed the end of the recording, initialized each unused sample to silence, and stopped advancing at the drain bound.
- [x] 1.3 @integration (agent) Inject access, disappearance and progress failures -> Fixed diagnostics covered missing devices, access refusal and loss. An empty backend list failed. A simulated clock accepted silent frame progress beyond the inactivity interval and refused a stalled device. All four targeted cases passed.

## 2. Build behavior

- [x] 2.1 @regression (agent) Check the ordinary build graph, host and Windows-target diagnostics -> The pinned maudio 0.1.16 wrapper needs its default engine types. maudio-sys 0.1.10 uses vendored C sources and pre-generated bindings and requires cc at least 1.11.3. The lock resolved cc 1.15.0 and find-msvc-tools 0.1.18. The delivery tooling tree excludes maudio. Platform host and Windows x64 and Arm64 Clippy passed. All 156 native macOS tests passed under instrumentation, covering 143 of 148 changed audio lines. Package coverage measured 6400 of 6788 lines, 94.28%, below the 95% threshold. The uncovered Unix attached-program path is addressed separately. Real hardware and native Linux and Windows execution remain unverified here.
