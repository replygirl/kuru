# Verification

## 1. Terminal results [critical]

- [x] 1.1 @regression (agent) Send a matched success with a refusal and partial ALLOW text to the staged batch reviewer -> The regression first failed with the old generic batch error. It now reports one metered refusal as ASK and sends no follow-up for it.
- [x] 1.2 @integration (agent) Exercise mixed and shuffled terminal stops on initial and deeper passes -> The loopback fixture returned three distinct terminal stops. The only follow-up was for an explicit UNCERTAIN. Five billed requests used 500 input tokens and 176 output tokens, costing 69,000 nanodollars at the test rates.
- [x] 1.3 @unit (agent) Try malformed, mismatched and unmetered rows, unknown stop reasons and historical replay -> All seven batch tests passed. Each known terminal stop ignored partial or absent text, rejected malformed messages and failed historical parsing. Injected private text was absent from diagnostics.
- [~] 1.4 @eval (agent) Compare on trusted main after merge -> defer: the dedicated service credentials are available only to trusted main. Record the first new comparison separately after merge. Do not reuse the failed results.

Connector tests passed with 789 ordinary tests and eight opt-in tests. Connector lint, formatting and documentation checks passed. Keyless checkpoint replay selected five, three and two prompts including the control, then stopped before qualification.
