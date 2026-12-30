<script setup lang="ts">
import { onMounted, ref, watchPostEffect } from "vue";
import { sectionElement } from "./guideSection";

const methods = [
  {
    id: "install-with-mise",
    name: "mise",
    summary:
      "With mise installed and active, select Kuru globally. Omit -g to select it for this project.",
  },
  {
    id: "install-with-homebrew",
    name: "Homebrew",
    summary:
      "Use Homebrew on Apple silicon or Linux (Arm64 or x64). Use the same manager for upgrades.",
  },
  {
    id: "installing-a-release-packaged-for-npm",
    name: "npm",
    summary:
      "Keep optional dependencies enabled so npm installs your platform’s executable. On Unix, use Node.js 24 or 26.",
  },
  {
    id: "install-with-the-shell-bootstrap",
    name: "macOS / Linux",
    summary:
      "Download and run the Bash installer. Add ~/.local/bin to your shell’s PATH for future terminals.",
  },
  {
    id: "install-with-powershell",
    name: "Windows",
    summary:
      "Run the installer in Windows PowerShell 5.1. The PATH change applies to this terminal.",
  },
];
const selected = ref(0);
const ready = ref(false);
const preview = ref<HTMLDivElement>();
const examples: Element[] = [];

onMounted(() => {
  for (const { id } of methods) {
    const block = sectionElement(id, 'div[class*="language-"]');
    if (!block) return;
    examples.push(block);
  }
  ready.value = true;
});

// Reuse the highlighted Markdown block and VitePress copy behavior.
watchPostEffect(() => {
  if (!preview.value) return;
  const block = examples[selected.value].cloneNode(true) as Element;
  block.querySelector("button.copy")?.classList.remove("copied");
  preview.value.replaceChildren(block);
});
</script>

<template>
  <div v-if="ready" class="install-methods">
    <fieldset>
      <legend>Installation method</legend>
      <label v-for="(method, index) in methods" :key="method.id">
        <input type="radio" name="installation" :value="index" v-model="selected" />
        <span>{{ method.name }}</span>
      </label>
    </fieldset>
    <p aria-live="polite">{{ methods[selected].summary }}</p>
    <div ref="preview"></div>
    <a :href="'#' + methods[selected].id">Full {{ methods[selected].name }} instructions</a>
  </div>
</template>

<style scoped>
.install-methods {
  margin-block: 24px 32px;
}
fieldset {
  display: flex;
  flex-wrap: wrap;
  column-gap: 22px;
  border-bottom: 1px solid var(--vp-c-divider);
  min-width: 0;
}
legend {
  font-size: 14px;
  color: var(--vp-c-text-2);
}
label {
  position: relative;
  cursor: pointer;
}
input {
  position: absolute;
  opacity: 0;
  width: 1px;
  height: 1px;
}
span {
  display: block;
  padding: 10px 0;
  font-size: 15px;
  font-weight: 650;
  border-bottom: 2px solid transparent;
}
input:checked + span,
label:hover span {
  color: var(--vp-c-brand-1);
  border-color: currentColor;
}
input:focus-visible + span {
  outline: 2px solid var(--vp-c-brand-1);
  outline-offset: 2px;
}
</style>
