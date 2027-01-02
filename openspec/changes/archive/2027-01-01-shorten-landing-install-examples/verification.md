# Verification

## 1. Home installation [critical]

- [x] 1.1 @regression (agent) check the generated landing page against the guide for all five methods before and after the change -> The focused example test failed on the original build, showing the five extra preambles and version lines. It passed after the change. All five command blocks and links match their guide counterparts with only the version line removed from the code.
- [x] 1.2 @e2e (agent) inspect desktop and mobile installation and copy each choice -> Chromium and WebKit each copied all five choices at 1440×900 and 390×844. Every choice persisted into Get started and back. The default block shrank from 206 to 153 px on desktop and 248 to 201 px on mobile. Reviewed screenshots of mise and PowerShell. Both mobile browsers also passed all five Copy actions on the private preview.
- [x] 1.3 @integration (agent) run the docs checks and inspect the static and Markdown versions of the homepage and guides -> `mise run docs:check` passed the build, lint, formatting, six example tests and public content, link and anchor checks. With scripts disabled the five home options retained their commands and links. The homepage Markdown has five links and zero version commands. Both full guides retain their setup text and all five verification commands.
