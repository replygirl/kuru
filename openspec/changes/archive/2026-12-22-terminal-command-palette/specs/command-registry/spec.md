## MODIFIED Requirements

### Requirement: Slash completion preserves editor and modal authority

The TUI SHALL offer registered names within the leading slash token and known local values within an argument. Completion MUST replace only the edited token and never invoke a handler. Matching, scrolling and cycling MUST be deterministic and bounded. Approval, instruction review, modal input and history recall MUST retain priority. Plain digits outside a modal prompt remain composer input.

#### Scenario: Ambiguous prefix and arguments
- **WHEN** a user types a slash prefix shared by multiple registered commands and presses completion repeatedly, then edits or enters arguments
- **THEN** the editor cycles only matching registered names in stable order, resets the cycle on editing, and never rewrites the argument text or launches a handler.

#### Scenario: Approval prompt owns input
- **WHEN** an approval or instruction review is active and the user presses a plain choice digit or completion key
- **THEN** the existing modal choice rules apply and the slash-command editor does not intercept the choice.

#### Scenario: Visible matches
- **WHEN** a leading slash name is edited
- **THEN** the list shows usage, summary and, during work, the actual busy policy, using exact, prefix, later name word and summary word order ignoring case and hyphens
- **AND** arrows scroll the visible selection without changing the text, even without colour.

#### Scenario: Enter with a command
- **WHEN** Enter accepts a name match or explicit selection
- **THEN** it runs once through ordinary dispatch or completes a missing required argument's command name
- **AND** ending the session, removing or reversing stored work requires a fully named command or explicit selection. Summary-only hits start unselected.

#### Scenario: Local values and dismissal
- **WHEN** the cursor follows a known name
- **THEN** the remaining usage is hinted and Tab or Enter on a deliberately selected value fills that argument without submitting
- **AND** unselected Enter submits as typed and Esc dismisses suggestions without changing text or cancelling work.
