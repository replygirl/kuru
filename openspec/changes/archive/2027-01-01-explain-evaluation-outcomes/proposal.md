# Explain synthetic evaluation outcomes

## Why

The first live comparisons left every OpenAI decision with the user and every interval repair unsettled. The aggregate results lose the distinction between confidence and probability, and between a failed tool and a turn limit.

## What Changes

- Record validated label probabilities, confidence and any separate risk score with the fixed case identities in the connector comparison tests.
- Report only known tool categories, outcomes, response status and limit reasons in the runtime trials. Check that unknown text stays private.
- Document how to interpret the records.

## Impact

The synthetic evaluations reuse the same choice validation, tasks, grades and cost plan. No changes to live requests, permissions, production history or CI topology. The added offline checks reuse existing fixtures.
