# Proposal

## Why

A shell command still writing useful output and a hook still exchanging a bounded request can time out solely because they ran past a built-in total. Fixed cleanup allowances also report uncertainty while the retained native owner can prove that shutdown is advancing. Both cases obscure actual stalls.

## What Changes

- Detect silence by default on hooks and shell calls, counting only bounded independent stream progress and observable lifecycle transitions.
- Preserve explicit command deadlines and an explicit active-hook aggregate, including the existing maxima. Remove the automatic active-time aggregate and retain invocation, byte and permission limits.
- Follow owned cleanup and registry retirement to confirmation or a reported stall, retaining real ownership after cancellation or an ambiguous result.
- Exercise real process fixtures, controlled clocks and configuration parity, and update public documentation.

## Capabilities

### New Capabilities

### Modified Capabilities

- `lifecycle-hooks` describes optional active-time caps, bounded silence and cleanup ownership.
- `configuration-schema` distinguishes omitted hook timings from explicit totals.
- `provider-tools` describes shell progress, caller deadlines and observable owner settlement.

## Impact

The private workspace's Rust hook settings represent omitted limits explicitly. Existing TOML values remain accepted. Reviewed authority distinguishes a configured deadline from default silence. Connector process owners, shell readers, runtime and terminal fixtures using those settings, schema, contributor and public documentation change together. No dependency, release, memory, credential, inference, protocol or process-authority expansion is required.

## Surfaces

- [x] interactive — shell tool help, failures and configuration reference
- [ ] deploy
- [x] integration — native command execution and configuration schema
- [x] agent-behavior — tool timeout behavior and hook dispatch
