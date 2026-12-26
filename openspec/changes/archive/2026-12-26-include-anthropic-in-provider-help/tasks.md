# Tasks

## 1. Document all built-in choices

- [x] 1.1 Update the provider help and its expected wording and check the installed manual, option help, all four shells and guidance for an unknown provider using the CLI fixtures.

## Observed checks

The original installed-help test expected a three-provider sentence missing from the generated manual. In a project with invalid configuration, the release binary offered all four built-ins for bash, zsh, fish and PowerShell. After updating the wording, the three CLI integration cases and 19 binding and help tests passed on macOS. The installed-help test checked the manual, option help, exact shell answers and absence of private state. Both an unknown provider flag and a configuration override produced guidance with all four names. Formatting passed.
