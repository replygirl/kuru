# Security policy

Kuru runs locally and coordinates model providers, isolated peer memories, tools,
MCP servers and A2A peers. There is no hosted Kuru service. Report issues against
the latest release.

## Reporting

Contact the [maintainer](https://github.com/replygirl) privately to arrange
vulnerability disclosure. Do not post vulnerabilities in public issues or include
live credentials, private conversations or memory databases. Include reproduction steps,
affected versions and the impact you observed. Responses depend on maintainer
availability; there is no response-time guarantee.

## Relevant boundaries

Report cross-project or cross-part memory exposure, bypasses of file-tool
capabilities, protocol authentication failures and unsafe installer updates here.
Report vulnerabilities in external providers or dependencies to their maintainers.
Approved shell commands default to unrestricted process permissions, including
access to private state. The [shell profiles](docs/configuration.md#shell-profiles)
describe the protections available on each host. On Windows, report problems with
the restricted process token, descendant isolation or checked file operations.
An unrestricted retry can repeat earlier effects. See [protocols](docs/protocols.md)
for the approval and result contract.

[Project memory sealing](docs/memory.md#project-protection) is optional.
It protects project text and subsequent native backups copied without
the key. Store and record IDs, sizes, dates, kinds and revision links
remain visible. Personal memory, readable exports, earlier backups,
preserved SQLite files, sign-in state, diagnostics and caches lie
outside that guarantee. Sealing cannot contain processes running as
the account owner and does not guarantee secure erasure. Never include
a recovery key in an issue, log or disclosure.

The project is provided under the [MIT license](LICENSE).
