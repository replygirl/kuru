# Proposal

## Why

Drawing the long-conversation fixture on a 140 by 50 terminal rose from 0.304 ms per frame on main to 0.869 ms on the combined release candidate. The welcome screen and picker slowed down too. The size-optimized build needed for existing updaters makes a whole-program switch back to speed impractical.

## What Changes

Compare release package optimizations on the same rendering code. Measure the remaining cost of splitting a single, bounded run of printable ASCII into individual graphemes only to join them again. Measure grouping the four constant color ranges of the welcome wordmark, which currently allocates and styles all 175 glyphs separately on every tall frame. Preserve the original text slices, wrap boundaries, centering, styling, links, controls and handling of Unicode. Retain only changes with a measured benefit within the existing archive limits.

## Benchmarks

The release `frame_cost_profile` fixture draws 200 frames of each
scene at 140 columns by 50 rows. It supplies 500 local messages and the
view retains the latest 128. The table reports median milliseconds per
frame on macOS Arm64. Each of five frozen executables ran ten times,
rotating and reversing their order to distribute background load.

| Scene | Main | Roadmap | Ratatui | + Row slices | + Wordmark |
| --- | ---: | ---: | ---: | ---: | ---: |
| Welcome | 0.1450 | 0.3780 | 0.1705 | 0.1675 | 0.1600 |
| Long conversation | 0.3300 | 0.9365 | 0.6085 | 0.3235 | 0.3145 |
| Picker | 0.3895 | 1.0845 | 0.6805 | 0.3950 | 0.3860 |

Main is `3f27bc27` and Roadmap is the combined `eb900c0ad9` tree before
tuning. The three experiments used the #523 application sources. The first
enabled speed optimization only for `ratatui-core` and `ratatui-widgets`
in addition to existing overrides. The second also kept plain printable
rows together. The final version grouped each wordmark line by color.
On this run the welcome scene still cost 0.015 ms more than main. In a
separate six-pair comparison with and without the wordmark change its
median fell from 0.1940 to 0.1835 ms. The comparison adds no
new timing assertions.

The final native release executable measured 123,207,632 bytes. Both the
87,445,079-byte archive and the expanded contents passed the existing
updater limits. A trial optimizing the whole application crate for size
at `s` in place of `z` produced a 158,348,656-byte CLI in the release test
build. That already exceeds the legacy 128 MiB expanded budget. No
whole-application profile change is retained.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Cargo release settings, terminal paragraph wrapping, welcome drawing and the contributor notes on release size. No new dependencies, API, terminal behavior, deployment steps or performance thresholds.

## Surfaces

- [x] interactive — verify the same terminal frames and input
- [ ] deploy — unchanged
- [ ] integration — unchanged
- [ ] agent-behavior — unchanged
