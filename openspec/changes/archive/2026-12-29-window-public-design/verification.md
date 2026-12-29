# Verification

## 1. H identity in the production documentation [critical]

- [x] 1.1 @manual (agent) inspect built home, guide and reference pages in a real browser at desktop and phone sizes in both palettes -> Inspected the local production build in both palettes, including the landing page, first conversation, mode guide and references. No horizontal overflow across 200 Chromium layouts at widths from 320 to 1920 px. Also passed 24 WebKit and 24 Firefox layouts.
- [x] 1.2 @e2e (agent) use keyboard navigation, search, theme control, mode previews and reduced motion in the browser -> Verified desktop and mobile skip links, local search, theme selection, copy, disclosures, six interactive mode previews and internal navigation. Verified reduced motion, offscreen and hidden pauses, route cleanup and eight JavaScript-disabled layouts. On this machine the desktop hero took 1.4 ms median and 1.5 ms p95 per callback across 73 samples.
- [x] 1.3 @equivalence (agent) run the existing documentation checks and compare page inventory and key URLs -> `mise run docs:check` passed for the production /kuru/ build. Retained all 21 static page paths and 260 existing heading IDs. No deployment or publication was requested or run.

## 2. Repository documentation

- [x] 2.1 @integration (agent) inspect the rendered README structure, its local links, install commands, support marker and companion guides -> Rendered README and the modes page locally. Verified 24 repository links and anchors, the unchanged support marker on line 3, all eight original command blocks, existing headings and the workshop example against its source.
