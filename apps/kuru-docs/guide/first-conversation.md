---
outline: 2
pageClass: getting-started
next:
  text: Everyday use
  link: /guide/everyday-use
---

# Get started {#your-first-conversation}

Install Kuru, connect a provider and ask your first question. Already installed? [Connect a provider](#connect-a-provider) or [try the interface offline](#try-it-offline).

## Install Kuru

<!-- #region quick-install -->

<ExampleSwitch kind="install">

<template v-slot:mise>

With [mise](https://mise.jdx.dev/getting-started.html) active, install Kuru globally.

<!-- #region command-mise -->

```sh
mise use -g github:replygirl/kuru
kuru --version
```

<!-- #endregion command-mise -->

[Full mise instructions](/guide/installation#install-with-mise)

</template>

<template v-slot:brew>

Use Homebrew on Apple Silicon Macs or glibc Linux on ARM64 or x86-64.

<!-- #region command-brew -->

```sh
brew install replygirl/kuru/kuru
kuru --version
```

<!-- #endregion command-brew -->

[Full Homebrew instructions](/guide/installation#install-with-homebrew)

</template>

<template v-slot:npm>

Keep npm’s optional dependencies enabled. On Unix use Node.js 24 or 26.

<!-- #region command-npm -->

```sh
npm install -g @replygirl/kuru@latest
kuru --version
```

<!-- #endregion command-npm -->

[Full npm instructions](/guide/installation#installing-a-release-packaged-for-npm)

</template>

<template v-slot:unix>

Use Bash on Apple Silicon Macs or glibc Linux. Keep `~/.local/bin` on your `PATH` for future terminals.

<!-- #region command-unix -->

```sh
curl -fsSL https://raw.githubusercontent.com/replygirl/kuru/main/packages/kuru-delivery/support/install.sh | bash
export PATH="$HOME/.local/bin:$PATH"
kuru --version
```

<!-- #endregion command-unix -->

[Full shell installer instructions](/guide/installation#install-with-the-shell-bootstrap)

</template>

<template v-slot:windows>

Use 64-bit Windows PowerShell 5.1. Add the install folder to your user `PATH` for future terminals.

<!-- #region command-windows -->

```powershell
irm https://raw.githubusercontent.com/replygirl/kuru/main/packages/kuru-delivery/support/install.ps1 | iex
$env:PATH = "$env:LOCALAPPDATA\Programs\kuru\bin;$env:PATH"
kuru --version
```

<!-- #endregion command-windows -->

[Full PowerShell instructions](/guide/installation#install-with-powershell)

</template>

</ExampleSwitch>

<!-- #endregion quick-install -->

Look for a version number. Kuru includes its database engine.

## Connect a provider

Open a terminal in the directory where you want to work. An empty folder works for this walkthrough. Choose a provider to update the commands below.

<!-- #region quick-provider -->

<ExampleSwitch kind="provider">

<template v-slot:codex>

Use your ChatGPT subscription. Kuru opens your browser for sign-in and picks a model automatically on a fresh install.

```sh
kuru login
```

On a remote terminal, use `kuru login --device`. [Sign-in options](/guide/authentication#sign-in-with-chatgpt)

</template>

<template v-slot:responses>

Make `OPENAI_API_KEY` available in your environment or secret manager. The [OpenAI Responses API](/guide/authentication#use-the-responses-api) has separate billing from ChatGPT.

```sh
kuru --provider responses models
```

Replace `MODEL_ID` below with an exact chat model ID from the list.

</template>

<template v-slot:anthropic>

Make `ANTHROPIC_API_KEY` available in your environment or secret manager. List the models available to your [Anthropic account](/guide/authentication#use-anthropic-messages).

```sh
kuru --provider anthropic models
```

Replace `MODEL_ID` below with an exact ID from the list. Anthropic Messages requires a model choice.

</template>

<template v-slot:compatible>

Start a [Chat Completions server](/guide/authentication#use-a-chat-completions-server) that can stream text and tool calls. Choose where to save the connection.

<!-- @include: ../reference/configuration.md#choose-file -->

Add this table to the file, adjusting the address for your server. Here `local` is a connection name. You can use it in any of the three files.

```toml
[providers.local]
protocol = "chat-completions"
api_base = "http://127.0.0.1:11434/v1"
```

```sh
kuru --provider local models
```

Replace `MODEL_ID` below with a model your server runs. If listing is unavailable, use the ID directly. This example assumes a keyless service on your machine.

</template>

</ExampleSwitch>

<!-- #endregion quick-provider -->

## Start a conversation

In the same terminal, run the command for your provider.

<!-- #region quick-launch -->

<ExampleSwitch kind="provider" follow>

<template v-slot:codex>

```sh
kuru
```

</template>

<template v-slot:responses>

```sh
kuru --provider responses --model MODEL_ID
```

</template>

<template v-slot:anthropic>

```sh
kuru --provider anthropic --model MODEL_ID
```

</template>

<template v-slot:compatible>

```sh
kuru --provider local --model MODEL_ID
```

</template>

</ExampleSwitch>

<!-- #endregion quick-launch -->

Kuru keeps [project history](/concepts/memory) locally. You can skip personal memory. If Kuru asks for [workspace approval](/reference/configuration#workspace-trust) or shows a [provider destination](./authentication#review-a-destination), check what will run and where your context will go. A live turn can use several model requests.

Type this **inside Kuru** and press <kbd>Enter</kbd>.

```text
A database migration stopped halfway through. Writes are still coming in. What should we check before rolling back?
```

## See who replied

Look for the speaker above the reply. Kuru's parts can answer alone or together. Once Kuru is idle, type `/drivers` to see [what shaped the reply](/concepts/frameworks#what-shaped-a-reply). Try `/parts` to see the active peers and their relationships.

[See a joint reply and its file reads](./everyday-use#see-who-replied) or compare how the [six frameworks](/concepts/frameworks) approach the migration.

## Come back later {#return-to-the-work}

Enter `/quit` to exit. Back in your terminal, run this from the same directory to continue the latest conversation. If the session is busy, wait for the [closing dream](/concepts/sessions#choose-the-triggers) to finish.

<!-- kuru-provider-follow -->

```sh
kuru --continue
```

A plain `kuru` starts a new conversation with your configured defaults. If you used `--provider` and `--model`, repeat those flags each time. [Save a provider and model](/reference/configuration#save-your-defaults) if you want to keep them.

## Try it offline

After installation, you can check the interface without credentials. Kuru may still ask you to review project instructions or settings.

```sh
kuru --provider demo
```

Type `/parts` or send a message. The demo echoes your input and reports the peers. It cannot answer the migration question or read files for you. Use `/quit` to leave, then [connect a provider](#connect-a-provider) for live replies.

## Next steps

- <span id="meet-the-pool"></span>[Meet the pool](./everyday-use#meet-the-pool) or <span id="make-it-yours"></span>[choose a model or mode](./everyday-use#make-it-yours).
- <span id="review-a-tool-request"></span>[Review a tool request](./everyday-use#review-a-tool-request) before you <span id="work-with-files"></span>[work with files](./everyday-use#work-with-files).
- <span id="read-formatted-conversations"></span>[Read formatted conversations](./everyday-use#read-formatted-conversations) and <span id="write-during-a-turn"></span>[write during a turn](./everyday-use#write-during-a-turn).
- <span id="start-in-another-project"></span>[Start in another project](./everyday-use#start-in-another-project).
- <span id="reduce-motion"></span>[Reduce motion](./everyday-use#reduce-motion) in the terminal.
