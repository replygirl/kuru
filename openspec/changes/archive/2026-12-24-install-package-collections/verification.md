# Verification

## 1. Single content identity [critical]

- [x] 1.1 @e2e (agent) Install and update a selected sample through the ordinary CLI from a directory and local archive -> The compiled CLI installed the selected field-notes document with the digest from its directory review. Repacking, updating from the saved archive, updating from the directory and removal all passed. Unselected contents did not enter review.
- [x] 1.2 @integration (agent) Exercise the public source parser, bounded download tests and a synthetic pinned repository export -> Three source connector fixtures passed, including actual loopback HTTP exchanges. The synthetic GitHub export with a PAX commit comment produced the local digest. Missing and changed revisions were rejected. No third-party account or live repository was required.
- [x] 1.3 @e2e (agent) Submit ambiguous, linked, malformed, escaping, duplicate, conflicting and oversized sources -> The compiled CLI and archive fixtures rejected ambiguity, duplicates, escaping members, changed identity, truncation, a linked source and oversized files. Failed updates preserved the prior approval and status. No directory was extracted.

## 2. Compatibility

- [x] 2.1 @regression (agent) Exercise package lifecycle, bounded readers, formatting, lint and docs -> Two source unit cases, eight package and SDK CLI cases, three archive and three connector tests passed on macOS. The integrated SDK launcher inherits the reviewed shell profile. Formatting, both lint targets and the documentation build with local links passed. Native Windows and Linux runs remain with CI.
