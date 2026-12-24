# Verification

## 1. Immutable comparison [critical]

- [x] 1.1 @integration (agent) use the packaged engine to compare live and candidate selections through a read-only role and reject wrong or moved selections -> The bundled read-only role produced the one known addition between an earlier main commit and a retained candidate after a concurrent write on main. An outdated candidate head, a candidate hash presented as main history, a malformed selector and an unknown hash returned typed refusals. Both the project head and complete retained ref listing were unchanged. A separate check queued a real candidate append between the initial and final ref checks using the existing FIFO writer guard. The in-flight comparison refused the new head.
- [x] 1.2 @integration (agent) seed multiple kinds, owners, layouts and historical schemas, filter and bound comparisons -> Six focused checks passed on macOS. A mixed fixture found ten logical changes across three owners, seven for the selected part with four omitted. Its summary re-key and two layout changes produced no logical churn. A later edit, forget and state update produced exactly three changes. A released v1 upgrade compared empty in both directions. Large owner groups, opaque legacy reports and 800 multilingual notes stayed inside the encoded budget and disclosed no raw state or private histories.

## 2. Managed access [critical]

- [x] 2.1 @integration (agent) compare from a managed client and verify the protocol pin after regeneration -> The managed two-writer fixture and remapped offline restore produced the same comparison as direct inspection on the captured head. An invalid selector kept its typed rejection through RPC. Reviewed the generated 2.14 sample for both selectors and the reply. The initial classification test identified the missing comparison in its expected read list. After adding that entry, all seven protocol tests passed without the recording variable.
- [x] 2.2 @e2e (agent) run the real CLI against isolated project memory without an account -> Two native CLI fixtures passed on macOS. With an explicitly empty API key the executable compared all owners, selected an exact Freudian ID despite the same ID in another mode, reported one omitted row and one live note excerpt, and returned no candidate or conversation text. Missing, malformed and mismatched selectors failed. The head, retained ref and fresh unprovisioned project remained unchanged.

## 3. Delivery

- [x] 3.1 @regression (agent) run focused regressions, formatting, lint, typechecks, docs and CoSpec -> The 14 distinct focused memory cases and both native CLI cases passed on macOS, including the additional in-flight candidate race. Formatting, host and Windows-target lint, and typechecks passed for memory, runtime and the terminal app. The docs build, content and links passed. Native Windows and Linux execution and workspace coverage remain with CI. No live account was used.
