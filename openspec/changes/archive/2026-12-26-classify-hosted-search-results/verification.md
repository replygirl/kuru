# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Run a local HTTP search rejection, then interrupt a sent request -> Before the fix the 400 loopback case failed. The real subscription client now recognizes all four tested HTTP rejections, and the runtime ledger fixture recorded Error on refusal and Unknown on loss, with one send per invocation. Both selected runtime tests and host Clippy passed.
- [x] 1.2 @regression (agent) Replay eight distinct citations and cite a retained address again -> The repeat-at-eight fixture originally returned a null answer. It now returns the cited answer, exactly eight addresses and truncated false, including when an action repeats a citation.
- [x] 1.3 @integration (agent) Mix a completed search with an unsuccessful action and independently try only unsuccessful actions -> The mixed-action fixture failed before the change. Afterward failed and incomplete secondary actions contributed neither evidence nor proof, and invented or nonterminal actions remained invalid. All nine focused connector checks passed.
