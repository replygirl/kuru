<script setup lang="ts">
import { computed } from "vue";
import { useData } from "vitepress";
import DefaultTheme from "vitepress/theme-without-fonts";
import type { Mode } from "./draw/modes";
import PartDrawing from "./PartDrawing.vue";
import Wordmark from "./Wordmark.vue";

const { page } = useData();
const notes: Partial<Record<string, { mode: Mode; caption: string }>> = {
  "guide/first-conversation.md": {
    mode: "ifs",
    caption: "In IFS mode, parts can form an alliance and reply together.",
  },
  "concepts/frameworks.md": {
    mode: "transactional",
    caption:
      "Inheritance asks Inquiry for evidence. Inquiry answers Inheritance, who can then reply to you.",
  },
  "reference/authored-modes.md": {
    mode: "workshop",
    caption:
      "In the workshop mode, Maker proposes a test. Reader checks the risks and answers you.",
  },
};
const note = computed(() => notes[page.value.relativePath]);
</script>

<template>
  <DefaultTheme.Layout>
    <template #nav-bar-title-before><Wordmark /></template>
    <template #sidebar-nav-before>
      <figure v-if="note" class="guide-note">
        <PartDrawing :mode="note.mode" />
        <figcaption>{{ note.caption }}</figcaption>
      </figure>
    </template>
  </DefaultTheme.Layout>
</template>
