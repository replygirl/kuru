# Package the native npm launcher

## Why

People who install command-line tools through npm should get Kuru's verified native executable with their first install. Neither putting every platform in one tarball nor running a downloader at install or first use meets the portability and offline requirements. The native updater must also recognize that npm owns those files.

## What Changes

- Generate the stable `@replygirl/kuru` wrapper and exact per-platform optional dependency packages from a complete checked candidate. Keep native bytes, licensing and platform selection explicit without lifecycle scripts.
- Launch the selected executable directly with the original arguments and standard streams, preserving signal and exit behavior. Refuse unavailable platforms or missing packages with an actionable explanation.
- Detect the resolved npm package layout on Unix and Windows. Prevent self-update effects, keep managed hints accurate and exercise an isolated registry and local package fixtures.
- Keep registry publication and live release verification in their own release workflow step, outside this local packaging change.

## Capabilities

### New Capabilities

### Modified Capabilities

- `repository-delivery` adds local native npm packaging, launch and ownership refusal on supported platforms.

## Impact

The delivery package owns the wrapper, local packaging helper, install recognition and tests. The CLI preflight and update notices use that recognition. No application runtime download, first-use installer, SDK, account access or publication is introduced.

## Surfaces

- [x] interactive — wrapper launch and update refusal
- [ ] deploy — registry publication follows separately
- [x] integration — npm selection, checked native archives, process handoff and update ownership
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape
