# Proposal

## Why

A one-shot check-in can start while no gateway is listening. Opening a fresh event session just to send could consume unrelated traffic. Ignoring an available pending stop request could contact someone after they asked Kuru to stop.

## What Changes

Give the gateway a send-only entry point for each service. Authenticate the installation through the existing bot account instead of starting another event stream. Check the pending Telegram update queue without confirming it and carry only possible off requests and completeness information to the authorization layer. Keep the stream limitations explicit for Slack and Discord.

## Capabilities

### New Capabilities

### Modified Capabilities

- `messaging-gateway` — authenticated one-shot senders and bounded inspection of pending off requests.

## Impact

Touches kuru-gateway, its synthetic transport tests and protocol documentation. The application still checks the paired sender, exact conversation, current workspace, grant and limits. This component does not start a schedule, activate a model or read ordinary conversation history.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — bounded authenticated bot API calls, closed loopback fixtures
- [ ] agent-behavior
