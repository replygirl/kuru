# Verification

## 1. Bound disclosure [critical]

- [x] 1.1 @integration (agent) open ordinary, moved and private workspaces, including a name needing URI escaping -> The focused macOS fixture checked an escaped space and hash in a public directory URI. A child inside an excluded state tree and a new directory at a moved workspace's old path both yielded an empty list. The existing private native-file exclusion test also passed.
- [x] 1.2 @integration (agent) issue associated and standalone requests on the real peer transports -> For each of the four negotiated versions, real stdio and HTTP peers received exactly one public workspace or no private workspace. The initial capabilities contained only roots with no listChanged flag. The HTTP reply preserved the session and version. An unsolicited follow-up on the idle pipe received method-not-found.

## 2. Verification

- [x] 2.1 @regression (agent) run protocol tests, build the docs and check links -> The initial broad run found a stale empty-capabilities expectation in alias isolation. I reviewed the other exact wire checks, including ToolHost progress-token expectations missed by the earlier mcp:: selection. The expanded mcp, RPC, private-state and preview filter passed all 116 cases. Four native CLI trust and projection tests passed. The public documentation build, content and links passed.
- [x] 2.2 @regression (agent) run focused static checks and the pinned CoSpec process -> Connector formatting, locked typecheck and host and Windows-target Clippy passed on macOS. Strict validation and archive readiness were checked with the pinned CoSpec workflow. Native Windows and Linux runs and combined coverage remain CI work. Only isolated local peers were used.
