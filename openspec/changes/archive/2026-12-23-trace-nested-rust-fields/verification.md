# Verification

## 1. PR selection [critical]

- [x] 1.1 @integration (agent) edit a leaf declaration and trace its enclosing types in a fixture -> The added fixture failed with only edited selected. It now selects audit_all and edited, excludes the sibling and an unrelated enclosing-type call, follows a helper and an exported leaf across packages, and preserves a full run when no ordinary test matches.
- [x] 1.2 @regression (agent) replay a CLI description edit against the combined terminal sources -> Replaying a one-line help edit on c8ffd57d selected all eight existing tests plus seven parser checks including the command tree audit. A first attempt that followed every enclosing-type use selected 126 tests and was narrowed to parser calls.
- [x] 1.3 @runtime (agent) compare representative real diffs and run repository, documentation and validation checks -> Ten workspace comparisons kept all 5,999 package/test pairs. Eight terminal comparisons retained the same 1,017 selections and two full fallbacks. Local awk replay took 0.453s versus 0.433s on identical inputs. Both PR planning fixtures, delivery lint, tooling checks, repository validation, docs and formatting passed.
