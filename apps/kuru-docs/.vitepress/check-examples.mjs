import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { createChoices, groups } from "./theme/choices.ts";

const defaults = { install: "mise", provider: "codex", scope: "user" };

test("choices stay independent and accept only recognized link and tab values", () => {
  const data = new Map([
    ["kuru.docs.install", "brew"],
    ["kuru.docs.scope", "constructor"],
  ]);
  const browser = {
    location: new URL("https://example.org/guide?provider=anthropic&ref=help#install"),
    history: {
      replaceState(_state, _title, url) {
        browser.location = url;
      },
    },
    sessionStorage: {
      getItem: (key) => data.get(key),
      setItem: (key, value) => data.set(key, value),
    },
  };
  const choices = createChoices(browser);
  assert.equal(choices.state.ready, false);
  assert.equal(choices.customized.value, false);
  choices.restore(browser.location.search);
  assert.deepEqual(choices.state.selected, {
    install: "brew",
    provider: "anthropic",
    scope: "user",
  });
  choices.select("scope", "local");
  choices.restore("?provider=__proto__&scope=invalid&key=ignored");
  choices.select("install", "toString");
  assert.deepEqual(choices.state.selected, {
    install: "brew",
    provider: "anthropic",
    scope: "local",
  });
  assert.equal(data.size, 3);
  assert.equal(data.get("kuru.docs.scope"), "local");
  const nextPage = createChoices(browser);
  nextPage.restore("");
  assert.deepEqual(nextPage.state.selected, choices.state.selected);
  assert.equal(nextPage.customized.value, true);
  nextPage.reset();
  assert.equal(nextPage.customized.value, false);
  assert.equal(browser.location.search + browser.location.hash, "?ref=help#install");
  const reloaded = createChoices(browser);
  reloaded.restore(browser.location.search);
  assert.deepEqual(reloaded.state.selected, defaults);
  assert.equal(reloaded.customized.value, false);
});

test("denied storage keeps choices inside the current app", () => {
  const blocked = createChoices({
    get sessionStorage() {
      throw new Error("denied");
    },
    location: new URL("https://example.org/"),
  });
  blocked.restore("?install=npm");
  blocked.select("provider", "responses");
  blocked.restore("");
  assert.deepEqual(blocked.state.selected, { ...defaults, install: "npm", provider: "responses" });
  assert.deepEqual(createChoices().state.selected, defaults);
  blocked.reset();
  assert.deepEqual(blocked.state.selected, defaults);
});

const built = (file) => readFileSync(new URL("./dist/" + file, import.meta.url), "utf8");
const guide = "guide/first-conversation";
const configuration = "reference/configuration";

test("static pages expose every alternative, with copyable launches and legacy targets", () => {
  const start = built(guide + ".html");
  for (const [name, group] of Object.entries(groups)) {
    const page = name === "scope" ? built(configuration + ".html") : start;
    for (const option of Object.keys(group.options)) {
      assert.ok(page.includes(`data-example="${option}"`), option);
    }
  }
  for (const anchor of [
    "your-first-conversation",
    "try-it-offline",
    "see-who-replied",
    "meet-the-pool",
    "read-formatted-conversations",
    "write-during-a-turn",
    "make-it-yours",
    "review-a-tool-request",
    "work-with-files",
    "return-to-the-work",
    "start-in-another-project",
    "reduce-motion",
  ]) {
    assert.ok(start.includes(`id="${anchor}"`), anchor);
  }
  const commands = (page) =>
    Array.from(built(page + ".html").matchAll(/<pre\b[^>]*>([\s\S]*?)<\/pre>/g), ([, body]) =>
      body.replace(/<[^>]+>/g, "").trim(),
    );
  const launch = commands(guide);
  const scripts = commands("reference/commands");
  for (const prefix of [
    "kuru",
    "kuru --provider responses --model MODEL_ID",
    "kuru --provider anthropic --model MODEL_ID",
    "kuru --provider local --model MODEL_ID",
  ]) {
    assert.ok(launch.includes(prefix), prefix);
    assert.ok(launch.includes(prefix + " --continue"), prefix);
    assert.ok(
      scripts.some((script) => script.includes("| " + prefix + " run ")),
      prefix,
    );
  }
});

test("all five installers are present in each static entry point and link to full instructions", () => {
  for (const page of ["index", guide, "guide/installation"]) {
    const html = built(page + ".html");
    for (const method of Object.keys(groups.install.options)) {
      assert.ok(html.includes(`data-example="${method}"`), `${page} missing ${method}`);
    }
    for (const target of [
      "install-with-mise",
      "install-with-homebrew",
      "installing-a-release-packaged-for-npm",
      "install-with-the-shell-bootstrap",
      "install-with-powershell",
    ]) {
      assert.ok(html.includes(`guide/installation#${target}`), `${page} missing ${target}`);
    }
  }
});

test("home shows just the guide installers and their links, without the version checks", () => {
  const home = built("index.md").split("## ")[0];
  const walkthrough = built(guide + ".md");
  const examples = Array.from(
    walkthrough.matchAll(
      /```(?:sh|powershell)\n[^`]+\nkuru --version\n```\s+\[Full .+? instructions\]\(.+?\)/g,
    ),
    ([example]) => example.replace("\nkuru --version", ""),
  );
  assert.equal(examples.length, Object.keys(groups.install.options).length);
  assert.equal(home.replace(/^---\n[\s\S]*?\n---\n/, "").trim(), examples.join("\n\n"));
});

test("Markdown downloads and the combined guide contain usable examples without Vue markup", () => {
  for (const file of [guide + ".md", "llms-full.txt"]) {
    const text = built(file);
    assert.doesNotMatch(
      text,
      /<\/?(?:ExampleSwitch|template)\b|v-slot:|<!-- (?:kuru-provider|@include:)/,
    );
    for (const example of [
      "kuru login",
      "OPENAI_API_KEY",
      "ANTHROPIC_API_KEY",
      "[providers.local]",
      "kuru --provider demo",
    ]) {
      assert.ok(text.includes(example), `${file} missing ${example}`);
    }
  }
  const config = built(configuration + ".md");
  assert.match(config, /\.kuru\/config\.local\.toml/);
  assert.doesNotMatch(config, /kuru config set .+ --user\b/);
});
