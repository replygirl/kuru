# Proposal

## Why

An approved MCP tool can still need a person's input. The terminal needs a private way to show a server's question and let the person answer or dismiss it while keeping the call cancellable.

## What Changes

- Negotiate form and link support only where the protocol allows it, and route associated requests over stdio and Streamable HTTP. Keep sampling unsupported.
- Add an ephemeral question channel. Only a local terminal's own prompt can supply a human respondent. Headless and attached clients return cancellation without blocking.
- Require explicit confirmation of complete answers and full URLs before dispatch. Exclude human waiting time from tool inactivity and keep cleanup, authority and cancellation intact.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` gains request-bound MCP elicitation and bounded transport handling.
- `chat-harness` gains foreground human questions with deliberate form and browser controls.

## Impact

The connector's question and MCP client code, runtime dispatch and original terminal driver, native UI, protocol fixtures and guides. No private wire change, credential storage, permission grants, control delegation, sampling or live browser fixture.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
