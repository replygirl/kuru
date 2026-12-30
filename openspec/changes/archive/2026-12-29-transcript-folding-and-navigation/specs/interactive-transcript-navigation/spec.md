# Spec Delta

## ADDED Requirements

### Requirement: Reversible public prompt folding
The interactive transcript SHALL compact long prompts, show a way to reveal the hidden rows and allow each to be expanded and collapsed by mouse or its current key binding. Folding MUST be local to the display and preserve the underlying public text.

#### Scenario: Inspect a long prompt
- **WHEN** a reader expands or collapses a long prompt
- **THEN** only the targeted prompt changes, its contents remain reachable and the action preserves the draft and active session

#### Scenario: Work with hidden text
- **WHEN** the reader finds a match below a fold or copies a folded prompt
- **THEN** search reveals the match and copying uses the original public text, including content hidden by folding

### Requirement: Direct return to live output
While reading earlier transcript rows the interactive view SHALL offer a visible one-step return to the selected session's latest output. The control MUST disappear when already following the tail.

#### Scenario: Return from an older page
- **WHEN** the reader chooses to jump to the latest messages after paging back
- **THEN** the view shows the newest available public rows, resumes following new output and preserves the draft
