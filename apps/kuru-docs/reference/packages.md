# Install and write packages

A package can bring skills, slash commands, themes, modes, hooks and MCP
servers into your personal configuration. Kuru reads a private copy at launch. Your sessions
keep the configuration they started with.

## Try the field notes package

From a source checkout, run the following with a built Kuru executable.

```sh
kuru package install apps/kuru-tui/samples/field-notes
kuru package list
kuru package inspect field-notes
kuru modes @field
```

Start with the [sample manifest](https://github.com/replygirl/kuru/blob/main/apps/kuru-tui/samples/field-notes/kuru-package.toml).
Read the prompts before installing. The review names the source,
version, contributions and SHA-256 of the manifest. Type `install` to
enable them or press Return to decline. Outside a terminal, the command
prints the review and exits without installing. After checking the content,
repeat with `--approve SHA256`, replacing `SHA256` with the full reviewed
digest. That digest identifies the bytes. It cannot tell you who wrote them.

<!-- @include: ../guide/everyday-use.md#launch-options -->

Start Kuru with the installed field mode.

<!-- kuru-provider -->

```sh
kuru --mode @field
```

In the terminal try `/contrast` followed by two explanations of an event.
The observation skill can supply a layout from its reference file. Choose
the camp theme from the theme menu. The field mode has an observer and an
analyst. All four contributions have the same user authority as personal
configuration. Installation leaves shell and file-write settings and permission
rules unchanged. An enabled MCP server can expose tools that Kuru calls
without another prompt. Set a matching `[[permissions]]` rule to `ask` or
`deny` before using the package if you want to restrict those calls.

## Install from a shared source

`kuru package install SOURCE [--select NAME]` accepts a directory, a
`.tar.gz` file, a direct public HTTPS link to one, or a GitHub reference.
Use `github:OWNER/REPO@COMMIT` with a full 40-digit hexadecimal commit ID.
Kuru checks the revision recorded in GitHub's archive. A branch, tag or
short ID will fail. Use a direct link without credentials, a query or a
fragment. Kuru follows no redirects and sends no account credentials.

The review covers the exact `kuru-package.toml` bytes of **one** package.
Repacking the same document keeps its digest. Inspect the contents before
approving, especially when replacing the source. Downloads happen only
when you request an install or update.

## Share more than one package

Start with this `kuru-collection.toml` at the top of the directory.

```toml
format = "1.0.0"
packages = ["field-notes", "observations"]
```

Put a matching `kuru-package.toml` in each named subdirectory. Keep the
index under 16 KiB and list 1 to 32 distinct package names. Choose one
member when there is more than one. The update command remembers the
installed name.

```sh
kuru package install ./collection --select field-notes
kuru package update field-notes ./collection.tar.gz
```

For an archive, put either the package or the collection at the root or
inside one common directory. Use regular files and directories with
relative paths. Links, duplicate names and paths through `..` are
rejected anywhere in the archive. The limits are 8 MiB compressed,
32 MiB expanded and 4,096 records. Kuru reads the selected document in
memory without extracting the tree.

To pack a local collection, run this from the directory that contains
`collection`. Use the same command with a single package directory to
share one package.

```sh
COPYFILE_DISABLE=1 tar --format=ustar -czf collection.tar.gz collection
```

Use the plain ustar format. Per-file PAX headers and long-name
extensions are rejected. `COPYFILE_DISABLE=1` keeps macOS resource
forks and extended attributes out of the archive. A GitHub export
can include its leading revision comment.

## Change an installation

```sh
kuru package disable field-notes
kuru package update field-notes
kuru package update field-notes ./revised-notes
kuru package remove field-notes
```

Disabling keeps the approved copy. Updating reads the saved source or the
new source you give it, requires the same package name and asks for a
fresh review. This also lets you re-enable a package. Editing the source
alone has no effect. If the stored content no longer matches its approval,
Kuru leaves it inactive and reports a change. Review an update or remove
it. Removing a package preserves its source, transcripts and memory.

The private inventory lives at `extensions/installed.json` under Kuru's
user configuration directory. Keep that directory outside your workspace.
Use the commands above to manage it. It accommodates 32 entries and up to
2 MiB including the encoded documents.

## Write a manifest

Use one UTF-8 file named `kuru-package.toml` in a directory. Include all
the content in that file. There is no build or install script. This small
package adds one slash command.

```toml
format = "1.0.0"
name = "field-notes"
version = "1.0.0"

[commands]
contrast = '''
---
name: contrast
description: Compare two interpretations of an event.
---
Which observation would distinguish the two explanations?
'''
```

Use a short lowercase name with letters, digits and single interior
hyphens. Use three decimal components for your version. The format supports
up to 256 KiB and 1 to 64 contributions per package.

| Table           | Content                                                                                                                                                                        |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `[skills.NAME]` | A `document` string containing the complete Markdown skill with its name and description. Optional `[skills.NAME.references]` maps quoted `"references/FILE.md"` keys to text. |
| `[commands]`    | Each key names a command without the slash. Its Markdown value begins with the matching name and a description.                                                                |
| `[themes]`      | Each value is the TOML text of a user theme. Use a built-in base and valid palette keys.                                                                                       |
| `[modes]`       | Each value is a [mode declaration](./authored-modes.md). Its ID must match the key.                                                                                            |

Built-in commands and themes are reserved. Project skills and commands take
precedence over personal files, which take precedence over package entries.
Personal themes take precedence over package themes. Modes follow the same
resolution rules as other authored files. Two enabled packages cannot supply
the same name for the same kind of contribution.

## Review programs

Read the proposed executable names, separate arguments, tool filters and
HTTP endpoints before installing. A hook receives its event data. An MCP
server may be contacted during tool discovery, before you ask for a tool.
**Programs run as your account.** They can read files and contact services
beyond a declared endpoint. Only install programs you trust. Installing a
package never answers a permission prompt or enables shell or file writes.

A package can name a program already installed on your system. These
example entries use two local programs and an HTTP server.

```toml
[[hooks.pre_turn]]
command = "review-input"
args = ["--check"]

[mcp.notes]
command = "note-index"
args = ["--stdio"]
allow_tools = ["lookup_*"]

[mcp.guide]
url = "https://example.org/guide"
```

Use one entry per hook and the same [event names and limits](./configuration#lifecycle-hooks)
as a personal hook. Count each hook and each server toward the 64 contributions.
Leave shared hook budgets in personal configuration. Use enabled servers with
one command or one URL. Keep secrets out of the entire manifest, including
arguments and URL paths. Environment references, environment maps, headers,
OAuth settings and URL queries are refused. A server needing credentials
belongs in your own configuration.

Your explicit event list, including an empty list, replaces the packaged
list for that event. An explicitly configured MCP alias replaces the whole
packaged server. Its credentials and arguments stay with your definition.
Disable the package and start a new session to stop using its contributions.

## Suggest packages to collaborators

Copy a digest from `kuru package inspect NAME` into the checkout's
`.kuru/config.toml`. Replace this example digest with the reviewed value.

```toml
[packages]
field-notes = "8155de4ac0198e9ffa958051d73328294ee376261adc9edc13e54eff74b9f89f"
```

You can list up to 32 names with lowercase SHA-256 digests. Run
`kuru trust status` to see which exact versions are enabled or missing.
A different digest needs a new workspace review. You can approve a
workspace with a missing package and decide separately whether to install
it. The declaration never downloads, installs or enables anything.

The documented package format follows semantic versioning. Kuru lists
breaking changes in release notes. The private inventory layout is internal.
