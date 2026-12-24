# Design

## Context

The normal model catalog may refresh credentials and retry. The existing update notice checks host-specific archives but can write cache state. Neither behavior is appropriate for an explicit diagnostic.

## Goals / Non-Goals

Provide bounded, independent observations from the same captured route. Leave sign-in, repair, inference, installed files, notice preferences and cache state untouched.

## Decisions

- Reuse model request construction and decoding behind connectors. The inspection path reads the current grant once and never enters the refresh or retry loop. Skip sending a near-expiry grant and distinguish local credential problems.
- Check the exact Responses manifest claim before resolving the selected environment name. Preserve the existing one-invocation review and avoid activating unrelated authority.
- Use the delivery package's existing bounded host manifest, comparison and ownership advice independently of the notice cache. Report validated versions only.
- Keep the existing report and exit priority. Add fixed checks only on explicit request. Treat an available update as informational and preserve usable facts if the other service fails.

## Operational surface

`kuru doctor [--online] [--json]` runs on all supported hosts. Only the authorized provider receives its own credentials. The release request carries none. No new listener, data directory, login, dependency or cache is required. Use isolated loopback peers for development and preserve the unmodified default report.

## Integration contract

The selected route receives one GET of its model catalog with that route's usual headers. Decode the ChatGPT model envelope or the Responses data array within existing response bounds. Map authentication, compatibility and transport failures to fixed findings. Validate one host-specific stable archive entry from the existing HTTPS checksum manifest. Apply connect and inactivity limits with no whole-body cutoff.

## Risks / Trade-offs

A successful catalog response only proves access to that operation. Some valid credentials may lack listing permission. Direct users to the existing explicit canary for inference. Never expose raw URLs, account identities, response text, configured variable names or tokens in findings.
