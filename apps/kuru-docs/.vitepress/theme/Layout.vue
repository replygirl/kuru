<script setup lang="ts">
import { computed } from "vue";
import { useData, useRoute } from "vitepress";
import DefaultTheme from "vitepress/theme-without-fonts";
import type { Mode } from "./draw/modes";
import PartDrawing from "./PartDrawing.vue";
import Wordmark from "./Wordmark.vue";
import ChoiceSummary from "./ChoiceSummary.vue";
import { provideChoices } from "./choices";

const choices = provideChoices(useRoute());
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
    <template #layout-bottom>
      <div class="visually-hidden" role="status">{{ choices.announcement }}</div>
    </template>
    <template #nav-bar-title-before><Wordmark /></template>
    <template #sidebar-nav-before>
      <figure v-if="note" class="guide-note">
        <PartDrawing :mode="note.mode" />
        <figcaption>{{ note.caption }}</figcaption>
      </figure>
      <ChoiceSummary v-if="choices.controls" />
    </template>
  </DefaultTheme.Layout>
</template>
