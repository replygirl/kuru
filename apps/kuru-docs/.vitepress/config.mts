import { defineConfig } from "vitepress";
import llmstxt from "vitepress-plugin-llms";

const base = process.env.KURU_DOCS_BASE || "/kuru/";

// Only opt-in shell examples launch a model. Inspection, account commands,
// offline fixtures and provider-specific features keep their literal text.
const providerFlags = {
  codex: "",
  responses: " --provider responses --model MODEL_ID",
  anthropic: " --provider anthropic --model MODEL_ID",
  compatible: " --provider local --model MODEL_ID",
};

export default defineConfig({
  title: "Kuru",
  description:
    "A Rust terminal harness built around persistent peers, private memories, and fluid relationships.",
  lang: "en-US",
  base,
  cleanUrls: true,
  appearance: "dark",
  lastUpdated: true,
  sitemap: { hostname: `https://replygirl.github.io${base}` },
  head: [
    ["meta", { name: "theme-color", content: "#18131b" }],
    ["link", { rel: "icon", type: "image/svg+xml", href: `${base}favicon.svg` }],
    [
      "link",
      {
        rel: "preload",
        href: `${base}fonts/manrope.ttf`,
        as: "font",
        type: "font/ttf",
        crossorigin: "",
      },
    ],
  ],
  vite: {
    plugins: [llmstxt({ excludeIndexPage: false })],
    resolve: { preserveSymlinks: true },
  },
  markdown: {
    config(md) {
      // Expand before highlighting so every alternative has an ordinary code
      // block, a native copy button and readable server-rendered HTML.
      md.core.ruler.after("block", "kuru-providers", (state) => {
        const html = (content: string) => {
          const tag = new state.Token("html_block", "", 0);
          tag.content = content;
          return tag;
        };
        state.tokens = state.tokens.flatMap((token, index, tokens) => {
          const marker = tokens[index - 1];
          if (
            marker?.type !== "html_block" ||
            !/^<!-- kuru-provider(-follow)? -->$/.test(marker.content.trim())
          )
            return [token];
          const launch = /(^|\| )kuru(?= |$)/gm;
          if (
            token.type !== "fence" ||
            token.info !== "sh" ||
            !token.content.match(launch) ||
            /--(?:provider|model)\b/.test(token.content)
          ) {
            throw new Error(`Expected a default Kuru launch in provider example: ${token.content}`);
          }
          const follow = marker.content.includes("-follow") ? " follow" : "";
          const panels = Object.entries(providerFlags).flatMap(([id, flags]) => {
            const code = new state.Token("fence", "code", 0);
            code.info = "sh";
            code.content = token.content.replace(launch, (command) => command + flags);
            return [html(`<template v-slot:${id}>`), code, html("</template>")];
          });
          return [
            html(`<ExampleSwitch kind="provider"${follow}>`),
            ...panels,
            html("</ExampleSwitch>"),
          ];
        });
      });
    },
  },
  themeConfig: {
    siteTitle: false,
    aside: "left",
    nav: [
      { text: "Get started", link: "/guide/first-conversation" },
      { text: "Installation", link: "/guide/installation" },
      { text: "Modes", link: "/concepts/frameworks" },
      { text: "Write a mode", link: "/reference/authored-modes" },
      { text: "Tools and permissions", link: "/reference/tools" },
      {
        text: "Keyboard reference",
        link: "/reference/commands#terminal-keys",
        activeMatch: "/reference/commands",
      },
      { text: "GitHub", link: "https://github.com/replygirl/kuru" },
    ],
    sidebar: [
      { items: [{ text: "Overview", link: "/" }] },
      {
        text: "Start here",
        collapsed: false,
        items: [
          { text: "Get started", link: "/guide/first-conversation" },
          { text: "Installation & updates", link: "/guide/installation" },
          { text: "Providers & models", link: "/guide/authentication" },
          { text: "Everyday use", link: "/guide/everyday-use" },
          { text: "Troubleshooting", link: "/guide/troubleshooting" },
          { text: "FAQ", link: "/guide/faq" },
        ],
      },
      {
        text: "Understand Kuru",
        collapsed: true,
        items: [
          { text: "Frameworks", link: "/concepts/frameworks" },
          { text: "Parts, relationships & memory", link: "/concepts/memory" },
          { text: "Data and privacy", link: "/concepts/data-privacy" },
          { text: "Threat model", link: "/concepts/threat-model" },
          { text: "Sessions & dreaming", link: "/concepts/sessions" },
        ],
      },
      {
        text: "Reference",
        collapsed: true,
        items: [
          { text: "Commands & shortcuts", link: "/reference/commands" },
          { text: "Configuration", link: "/reference/configuration" },
          { text: "Write a mode", link: "/reference/authored-modes" },
          { text: "Install packages", link: "/reference/packages" },
          { text: "Tools & permissions", link: "/reference/tools" },
          { text: "Lifecycle hooks", link: "/reference/hooks" },
          { text: "MCP servers", link: "/reference/mcp" },
          { text: "A2A peers", link: "/reference/a2a" },
          { text: "Embed Kuru in Rust", link: "/reference/sdk" },
        ],
      },
    ],
    search: { provider: "local" },
    outline: { level: [2, 3], label: "On this page" },
    docFooter: { prev: "Previous", next: "Continue" },
  },
});
