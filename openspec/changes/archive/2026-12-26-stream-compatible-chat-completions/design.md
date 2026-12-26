# Design

## Context

Sections already resolve to a checked connection. A transport receives typed blocks and a current-message boundary. It can emit normal progress and usage through the existing provider sink. Request sizing can run before dispatch, and again with less history if a request would overflow.

## Goals / Non-Goals

Keep routing in the core, protocol mechanics in connectors, and tool authorization in the runtime. No new credential store, external agent loop, image transport, history format, hosted model dependency or automatic provider switching is involved.

## Decisions

- Resolve a typed protocol at section selection. Distinguish its claim, context recipient and catalog route from Responses even at an identical URL. Treating a familiar hostname as a protocol would route data and model facts across an approval boundary.
- Share the HTTP attempt loop below authentication. A configured request arrives with its own headers. Only the fixed subscription path receives authority to rotate a login. Duplicating retry and progress logic risks omitting a dispatch check or miscounting worker attempts.
- Build the wire form once per projection for sizing or dispatch. Reuse the strict schema checker, gated by a positive model capability. Sizing a generic request object would omit function framing or prior continuation data.
- Assemble indexed calls from completed SSE records and accept only a terminal finish reason and stream marker. Early argument deltas cannot authorize work. Keep reasoning in a bounded private pending exchange with actor, turn and recipient checks. Keep historical roles intact, since changing assistant or tool history into user commands would change its authority.
- Use one contract with named fixtures for documented Ollama, vLLM and DeepSeek differences. Product branches selected by an endpoint name would behave incorrectly on proxies and custom deployments.

## Risks / Trade-offs

- [Unreported capabilities] → Keep unavailable usage and facts absent. Prefer explicit model selection and labelled local estimates to speculative remote probes.
- [Server requires thinking from a previous session] → No durable replay. Surface a fixed error, document the limitation and never synthesize old reasoning.
- [Sensitive input in failed responses] → Classify bounded HTTP and SSE symptoms without echoing received content. Test with sentinel values in malformed frames.
- [Live availability varies] → Run deterministic fixtures in native tests and keep an explicitly opt-in, numeric-loopback real-server check separate.

## Integration contract

The core validates and selects the protocol, endpoint and optional variable. The connector owns `GET /models` and `POST /chat/completions` beneath the selected base, with JSON bodies and SSE records. Native tests use private loopback HTTP and a hidden fake key. No SDK, provider-specific identity table or credential migration is needed. Model and call IDs remain strings, stream indices order fragments, and only explicit IDs on typed current receipts pair with pending calls. The runtime retains Kuru's existing approval and accounting paths.
