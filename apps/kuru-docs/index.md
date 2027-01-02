---
layout: false
isHome: true
title: A harness for composite agents
---

<Landing>

<template v-slot:install>

<ExampleSwitch kind="install">

<template v-slot:mise>

```sh
mise use -g github:replygirl/kuru
```

[Full mise instructions](/guide/installation#install-with-mise)

</template>

<template v-slot:brew>

```sh
brew install replygirl/kuru/kuru
```

[Full Homebrew instructions](/guide/installation#install-with-homebrew)

</template>

<template v-slot:npm>

```sh
npm install -g @replygirl/kuru@latest
```

[Full npm instructions](/guide/installation#installing-a-release-packaged-for-npm)

</template>

<template v-slot:unix>

```sh
curl -fsSL https://raw.githubusercontent.com/replygirl/kuru/main/packages/kuru-delivery/support/install.sh | bash
export PATH="$HOME/.local/bin:$PATH"
```

[Full shell installer instructions](/guide/installation#install-with-the-shell-bootstrap)

</template>

<template v-slot:windows>

```powershell
irm https://raw.githubusercontent.com/replygirl/kuru/main/packages/kuru-delivery/support/install.ps1 | iex
$env:PATH = "$env:LOCALAPPDATA\Programs\kuru\bin;$env:PATH"
```

[Full PowerShell instructions](/guide/installation#install-with-powershell)

</template>

</ExampleSwitch>

</template>

## Start in your own terminal

[Get started](/guide/first-conversation) with your ChatGPT subscription. Run `kuru login` and then `kuru` in a project directory. You can also [choose another provider](/guide/first-conversation#connect-a-provider) or [check the interface offline](/guide/first-conversation#try-it-offline).

## Different perspectives. Shared work.

Kuru starts with a pool of equal peers. Each has its own role and persistent memory, can address another peer directly, and can participate in a temporary speaking relationship. A bounded runtime schedules their work and enforces permissions.

Choose IFS, polyvagal, Freudian, Jungian, Transactional Analysis or Dialogical Self. Each framework changes who takes part and how they respond to one another. You choose your model and tools separately. Kuru interprets psychological ideas in software and makes no claim of consciousness or clinical treatment.

<FrameworkPortrait />

| Start with a question            | Find the answer                                                       |
| -------------------------------- | --------------------------------------------------------------------- |
| What changes between frameworks? | [Meet the parts and their roles](/concepts/frameworks)                |
| What does each peer remember?    | [Understand memory and relationships](/concepts/memory)               |
| Can I return to earlier work?    | [Resume a session or run a dream](/concepts/sessions)                 |
| How do I connect my own tools?   | [Configure MCP servers](/reference/mcp)                               |
| Where do my settings live?       | [Inspect configuration and project choices](/reference/configuration) |

## Familiar where it matters

Chat in the terminal or run a prompt from a script. Read project files, opt into writes or shell commands, follow `AGENTS.md`, and connect MCP tools or external A2A peers. The ordinary working surface stays small; the peer pool is where Kuru takes a different shape.

[Get started →](/guide/first-conversation)

</Landing>
