# Verification

## 1. Dialog ownership [critical]

- [x] 1.1 @regression (agent) run the existing native pool inspection fixture on either side of the fix -> The native pool inspection failed both on Ubuntu and locally with an unrelated previous prompt visible above the roster. After the change the same unmodified test passed locally, including navigation through the review and returning to the draft.
- [x] 1.2 @integration (agent) open and close a picker with ready welcome entries at wide and compact sizes -> The delayed-read test passed at 120×35, 80×24 and 48×19. During a picker there were no previews or session rectangles. On close the displayed text and full resume ID returned. All six scoped tests passed, including the real resume and removal flow.
- [x] 1.3 @manual (agent) inspect the reproduced failure and the restored welcome frames -> Compared the failed inspection frame with the corrected 80- and 120-column welcome captures. Both eligible public prompts remained visible on welcome, with separate rows for each session.
