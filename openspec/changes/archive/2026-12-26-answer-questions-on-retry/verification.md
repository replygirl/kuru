# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Start an eligible interactive retry and ask a person for input -> The attended retry fixture failed to answer before the fix. It passed after carrying the prompt inbox on the original non-UUID turn. All 11 focused runtime cases passed.
- [x] 1.2 @e2e (agent) Drive the terminal question, dismissal and interrupted turn flows -> The real terminal case public_question_answers_dismissal_interrupt_and_headless_retry passed on macOS. Seven UI tests also passed, including field visibility, dismissal, draft restoration and literal Markdown.
- [x] 1.3 @runtime (agent) Replay a settled question and fork the conversation -> The replay and fork case kept the question separate from the waiting draft. The racing stop recorded the answer once. Clippy passed on the affected host targets.
