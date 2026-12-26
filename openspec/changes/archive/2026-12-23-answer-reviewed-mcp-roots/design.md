# Design

## Context

Both transports share a request-local observer. The host receives a retained directory and a checked private-data exclusion before opening configured servers. The four negotiated revisions support roots. The stateless revision does not require them.

## Goals / Non-Goals

Use the already reviewed workspace. Do not infer a directory from a server-provided path, enumerate other roots, introduce a preference or change the permissions of tools or subprocesses.

## Decisions

Carry the retained root or an explicit exclusion from the host. Revalidate its directory identity at the time of the request, off the async executor. Construct the URI with the existing URL library so separators, spaces, Windows drives and reserved characters have one representation. Building a URI from process cwd or accepting the peer's proposed path could disclose an unreviewed directory.

Bind the reply to a currently active exchange after successful initialization. Pass no disclosure context to a standalone reader. This preserves the server-request association rule and makes retained idle traffic safe to discard.

## Risks / Trade-offs

The retained name can be moved or replaced after initialization. On failed revalidation disclose no directory path. A roots response is a workspace hint and cannot restrict another process.

## Integration contract

On revisions 2024-11-05 through 2025-11-25 the client advertises an empty roots capability object, with no change subscriptions. A supported `roots/list` response uses the server's JSON-RPC identifier and returns either a single `file` URI or an empty array. Preserve the existing authorized HTTP endpoint, headers and session for responses.

## Operational surface

Reuse the existing process, HTTP and filesystem boundaries without new dependencies. A fixture under a temporary directory with a private child exercises the same host exclusion path as ordinary application setup.
