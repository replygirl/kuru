# Verification

## 1. Find a key or command [critical]

- [x] 1.1 @e2e (agent) filter production HTML by key, action and slash command, test no matches and clearing -> Chromium, Firefox and WebKit found F4, Ctrl+R, queue, /drivers and /mode and distinguished F1 from F11 and F12. Empty, Escape, Clear and client-side page revisits restored the table without opening global search.
- [x] 1.2 @manual (agent) inspect desktop and narrow reference views in a browser -> Inspected the built reference in Chromium at 320, 390 and 1440 px. Keycaps and action text wrap with the field and focus ring in view.

## 2. Choose an installer [critical]

- [x] 2.1 @e2e (agent) exercise every method with pointer and keyboard and intercept clipboard writes -> Chromium, Firefox and WebKit selected all five installers with arrow keys and clicks. Intercepted clipboard content matched each installation section. Every details link reached its heading.
- [x] 2.2 @manual (agent) inspect method selection and long commands at narrow and wide widths -> Inspected 320, 390 and 1380 px layouts in light and dark themes. Options wrap, the active choice is underlined and only the code region scrolls. Rechecked Copied feedback without a superimposed icon.

## 3. Keep the manual reachable

- [x] 3.1 @integration (agent) build and check the docs and compare static pages and deep links -> `mise run docs:check` passed formatting, lint, build, links and anchors. Chromium retained all 265 heading IDs across 200 page/width checks. Both changed articles retained their tables, examples and 44 heading IDs without JavaScript.
