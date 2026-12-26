# Proposal

## Why

A parent shell can keep standard input open for an entire test job. Headless fixtures that inherit it stall before reaching their assertions. Two overlap checks also race slow hosts and a closing TCP peer.

## What Changes

- Give the CLI cancellation and delivery selector subprocesses empty input. Exercise them and the already isolated authored-mode exit dream with a held-open pipe.
- Wait for observable runtime progress in both read overlap fixtures and let the server close after a complete response.

## Impact

Test-only changes in the CLI, delivery and runtime packages. The selector must still detect input leaks from its own filtering loop. The runtime must still settle the second read first and present results in request order.
