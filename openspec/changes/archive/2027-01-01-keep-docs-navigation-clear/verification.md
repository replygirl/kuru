# Verification

## 1. Navigation and inline examples [critical]

- [x] 1.1 @regression (agent) open the built guide in desktop and mobile layouts before and after the fix -> The same assertion failed before removal and passed afterward in Chromium and WebKit at 1440×900 and 390×844. Overview and Get started are the first links. The gap between the illustration and Overview went from 300 to 38 px on desktop and 294 to 32 px on mobile.
- [x] 1.2 @e2e (agent) change installer, provider and scope and navigate to another page -> Both engines passed all 60 combinations of installer, provider and scope using inline links and copy buttons. Keyboard selection, reload, reset, direct links and navigation with denied storage passed. Each engine also followed the mobile Reference menu to Configuration, copied the selected launch command and reset the examples on the private preview.
- [x] 1.3 @manual (agent) inspect desktop and mobile screenshots and run the docs checks -> Reviewed the desktop sidebar, phone menu and footer screenshots. The desktop artwork and caption remain in place, with the guide links immediately below. The phone menu opens on Overview. Reset appears in the footer after a change. `mise run docs:check` passed, including all five example tests and the generated content, link and anchor checks.
