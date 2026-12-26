# Tasks

## 1. Hold unfinished work

- [x] 1.1 Implement one bounded inbox. Check a loopback approval after a repeated delivery and inspect every actual polling offset.
- [x] 1.2 Keep malformed and unrelated rows ordered. Reject premature settlement, changed prefixes, full windows and nested pending work with state assertions.
- [x] 1.3 Reset offsets at startup, after confirmation by an empty page, on clock reversal and on expiry. Verify a smaller new ID and the offset used after failure.

## 2. Integration

- [x] 2.1 Describe polling and retry behavior in the protocol guide. Run the gateway package, static checks, docs verification and Cospec gates.
