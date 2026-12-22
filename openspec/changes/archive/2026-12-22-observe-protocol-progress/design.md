# Design

## Context

The same HTTP builder serves MCP discovery, OAuth and outbound A2A. MCP adds an outer timer around HTTP responses and a separate timer around an entire stdio exchange. Web fetch has a separate client with exact destination pinning. Login can wait for browser input or an issuer's device grant.

## Goals / Non-Goals

Use observable protocol events to recognize progress. Preserve the dispatch owner, request limits and authorization boundaries. Shutdown of owned processes stays with the following native cleanup change. New MCP capabilities, request retries and user configuration are out of scope.

## Decisions

- Use the pinned [reqwest per-read timer](https://docs.rs/reqwest/0.13.5/reqwest/struct.ClientBuilder.html#method.read_timeout) for the first HTTP response and subsequent body frames. A whole-request wrapper would still cut off streaming replies or a resumed SSE GET. Keep stalled setup detection and bound web fetch's independent resolver separately.
- Apply the stdio inactivity window to each write, flush and wait for additional buffered bytes. A timer around a whole line would miss partial frame progress. Keep one response identity and enforce the existing side-message limit across notifications and server requests.
- The [MCP lifecycle guidance](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle#timeouts) recommends a maximum even with progress. Kuru deliberately uses inactivity plus bounded response data, side exchanges and stalled resume attempts instead. This permits slow valid replies without allowing endless peer-controlled exchanges or replaying accepted calls.
- Start browser state validity when the authorization URL is ready. Require a fully validated callback before state expiry, even if an unauthenticated peer connected earlier. Each fragment renews only the peer inactivity interval. Keep device expiry relative to the returned grant. Honor the [RFC 8628 polling rules](https://www.rfc-editor.org/rfc/rfc8628#section-3.5) within that grant. Restarting expiry at the first poll or capping the resulting interval could misrepresent issuer authorization.
- A lock that stays held provides no acquisition progress. Keep nonblocking probes under the existing contention allowance. Time never authorizes lock removal. The access-token lifetime ceiling validates credential metadata and does not schedule work.

## Risks / Trade-offs

- **A lost reply could trigger a second mutation.** Preserve request-level cursor state, no-replay, unknown effect and alias-local refusal tests.
- **Untrusted input could keep work alive.** Retain byte, callback, redirect and side-message limits alongside stalled-read tests. Reject unrepresentable timing before arithmetic or sleeping.
- **Timing tests could depend on machine load.** Advance a paused clock at observed I/O boundaries and drive native transport fixtures with request and reply gates.
- **An absolute timer could hide in another layer.** Exercise actual client builders and peer paths through a response that lasts longer than a single inactivity window.

## Operational surface

The CLI and TUI retain their existing OAuth prompts and entry points. All exercised endpoints and credentials are isolated fixtures. No network listener, secret format, deployed service or default access policy changes. HTTP reads and stdio traffic may now continue across the old lifetime when progress is visible.

## Integration contract

The connector owns the configured MCP endpoint and stdio peer. A request keeps its original JSON-RPC ID, exact alias and retained resource across all reads and authorized resume GETs. Kuru owns only the existing loopback OAuth callback. The issuer supplies device lifetime and interval as positive seconds. A successful token response still passes checked parsing and alias-bound storage before publication. Loopback HTTP, checked stdio scripts and an isolated CLI project exercise those same contracts without a live provider.
