# Verification

## 1. Crowded portraits and activity [critical]

- [x] 1.1 @regression (agent) Render a 36-part mode in both portrait sizes -> Before the fix, the 76 by 20 welcome view lost Reader 01. It now keeps all 36 names. At 29 by 10 all 36 separate numbers match the roster. At 12 by 3 the view offers `/parts`.
- [x] 1.2 @regression (agent) Send omitted peer work through a busy roster and render the sidebar -> The original sidebar had no Activity heading. A first correction clipped Reviewer 33 and Reviewer 34 to the same text and hid the IFS portrait as soon as an event arrived at 120 by 37. Ten checks now pass, including all four distinct recent omissions, the one actual delivery route and a stable seven-part IFS portrait at 120 by 37 and 38.
- [x] 1.3 @e2e (agent) Drive the demo provider in a real PTY with 36 long contributions -> In a real 156 by 41 macOS PTY the old view hid Activity. At 156 by 90 both sent and omitted drafts ended in `contribut…`. With an authored mode asking for all contributions and 240 four-byte characters, the demo sent 32 contributions. The fixed terminal showed `draft omitted` for readers 33 through 36 at both sizes alongside the settled response.
- [x] 1.4 @manual (agent) Inspect completed frames on compact and wide terminals, including a built-in and the roster command -> Inspected completed PTY frames. The original and fixed 80 by 25 IFS portrait rows matched. The 120 by 37 sidebar retained the roster. At 38 by 23 and 80 by 26 the 36 numbers appeared in order. At 156 by 41 and 90 the welcome showed 36 different names. `/parts` let me select Reader 36 of 36. The short 38-column check used a smaller prompt to keep the start of the answer in view.

## 2. Compatibility

- [x] 2.1 @integration (agent) Check the terminal tests, lint and docs -> The macOS app suite passed 1,038 tests including 230 active terminal cases, with 12 ignored. All 17 release visual tests passed. Formatting, host and Windows-target Clippy, the docs build and link checks passed. With builds stopped, 12 alternating samples of 200 frames per view at 140 by 50 gave median ms/frame before and after of 0.138 and 0.137 at welcome, 0.269 and 0.267 in a long conversation, and 0.330 and 0.327 in the picker. With concurrent builds the largest change was +0.003 ms/frame.
