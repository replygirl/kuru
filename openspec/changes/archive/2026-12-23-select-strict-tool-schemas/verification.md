# Verification

## 1. Responses tool requests [critical]

- [x] 1.1 @integration (agent) Compare repeated builds with eligible, optional and ineligible tools on both Responses paths -> Captured subscription and custom request builds kept tool order, verified measured bytes and strict flags, and preserved the original server schema and pending arguments.
- [x] 1.2 @integration (agent) Exercise a real HTTP fixture and inspect the request and refusal path -> The HTTP refusal fixture saw the expected parameters once with no downgraded retry. All nine focused connector cases passed.
- [x] 1.3 @unit (agent) Probe required keys, nesting, enum and schema size and unsupported constructs -> Shape, branch, reference, numeric limit, depth, enum and codepoint boundary assertions passed along with real native catalog projection.

## 2. Argument behavior [critical]

- [x] 2.1 @eval (agent) Compare omitted arguments and nulls through native tool handling and review -> Native null and omission projections matched. Required fields, nested data and MCP-owned values survived, including when routing metadata was removed.
- [x] 2.2 @integration (agent) Recheck hook and permission behavior with argument rewrites -> All five runtime hook and permission cases passed, including rewritten off-root reads, tool substitution and denied background shell commands. Host and Windows Clippy, tooling lint and docs checks passed.
- [~] 2.3 @runtime (human) Confirm subscription acceptance with authorized live login -> defer: Live sign-in and the ignored subscription acceptance run require the account owner. The owner asked to do that after implementation.
