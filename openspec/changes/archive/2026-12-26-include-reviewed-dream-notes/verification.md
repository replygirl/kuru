# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @e2e (agent) Record a dream after an attributable turn and select that sequence -> The real CLI first refused the selected record. After the fix, preview and confirmed HTML included the promoted reflection's text with the expected author and excluded its private history and dream identity. The CLI also refused changed selections without publishing.
- [x] 1.2 @regression (agent) Select a digest or an original hidden by substitution -> The plain and sealed digest regressions passed on managed Dolt. The CLI refused a digest without publishing the file or its contents. The documentation build, content and local link checks passed.
