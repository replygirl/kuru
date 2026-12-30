# Verification

## 1. Exact rendered labels

- [x] 1.1 @regression (agent) run the isolated Git and test runner fixture before and after the change -> On macOS the original fixture selected only touched. The corrected run selected new_heading and old_heading as well, including the reader through a file-local helper. Unchanged neighbors, a partial label and unrelated JSON-RPC fields stayed out. An empty primary selection still ran the full owner. All 547 enabled delivery tests passed.
- [x] 1.2 @integration (agent) replay the welcome change with the Windows assertion present on both sides and sample adjacent changes -> Replaying 816af1183 to b3d8a7926 with the Windows preview assertion in both trees raised pr-tests.sh --count from 399 to 400. Only the reopened ConPTY test was added. The approval change gained five related readers with none removed. The original diff without that assertion, folding, inspection and general mouse controls kept byte-identical selections.
- [~] 1.3 @runtime (agent) check the hosted GitHub Actions PR test plan and required gate -> defer: The archived change must be pushed before GitHub can run the PR workflow. Local code formatting, repository tooling and delivery lint passed.
