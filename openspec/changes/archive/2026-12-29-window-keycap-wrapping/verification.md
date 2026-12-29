# Verification

## 1. Responsive documentation [critical]

- [x] 1.1 @regression (agent) measure real key labels in the built shortcut table and tool guide at 390 px -> The original Page Down label occupied two boxes in all three browsers. Page Up also split in the tool guide in Chromium and WebKit. The corrected labels each occupied one box. Across six pages at 30 widths per browser no key crossed a table cell or viewport.
- [x] 1.2 @regression (agent) open the built tool guide at 768 px without JavaScript -> Before the fix the first item covered the wordmark and the header extended to 817 px in all three engines. Afterward all seven links fit within the header on two rows. Each engine passed 76 layouts without JavaScript.
- [x] 1.3 @manual (agent) inspect phone, tablet and desktop layouts in Chromium, Firefox and WebKit -> Inspected the key labels, two-row header and overflow menu. Each engine passed 200 layouts at 320 to 1920 px with all 260 original heading IDs intact.
- [x] 1.4 @e2e (agent) check the hydrated header and the production export -> Verified all seven destinations between the bar and menu across 19 resizes per browser. Keyboard activation and focus return, overflow navigation, mobile drawer, search and result navigation passed in each engine. `mise run docs:check` passed on the local production build.
