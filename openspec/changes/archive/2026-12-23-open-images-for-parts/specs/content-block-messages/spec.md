## ADDED Requirements

### Requirement: Keep image results with their invoking part

A successful actor image read SHALL associate the checked image with its own typed tool result in the private history and on the matching model continuation. The ordinary textual result SHALL pass through the tool host's redaction boundary. Kuru MUST NOT include pixels in tool cards, hooks, plain command output, public observations or another part's context.

#### Scenario: Later continuation

- **WHEN** a provider requests an image and follows up on the admitted call ID
- **THEN** its private tool result contains a successful receipt and the matching image, and any later selected history preserves those blocks

#### Scenario: Untrusted apparent image data

- **WHEN** another tool returns an apparent image or the model embeds pixel-like data in its arguments
- **THEN** this creates no typed image tool result and grants no authority to read a file
