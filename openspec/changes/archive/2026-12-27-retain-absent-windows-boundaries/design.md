# Design

## Context

A reserved directory has no file identity until it exists. Rust's path prefix
comparison distinguishes casing in the suffix below the last held directory.

## Decisions

Keep the parent identity check and compare each remaining Windows component
separately. A partial name cannot cover a sibling. Unicode case comparisons
must preserve native names, including unpaired UTF-16 units.

## Integration contract

The audited Windows filesystem module calls `CompareStringOrdinal` with explicit
UTF-16 lengths and case folding enabled. A comparison error propagates through
`DirectoryExclusion`. The process environment sort comparator treats unknown
results as an ordering, so it is unsuitable for an exclusion.

## Risks / Trade-offs

In a case-sensitive Windows directory the missing reservation can temporarily
cover both spellings. Once the directory exists, exact retained native identity
decides coverage. Private open verification and Unix behavior stay unchanged.
