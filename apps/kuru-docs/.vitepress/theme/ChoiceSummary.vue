<script setup lang="ts">
import { withBase } from "vitepress";
import ChoiceIcon from "./ChoiceIcon.vue";
import { groups, useChoices } from "./choices";

const { state, reset } = useChoices();
</script>

<template>
  <section class="choice-summary" aria-label="Your choices">
    <div class="heading">
      <strong>Your choices</strong>
      <button type="button" aria-label="Reset documentation choices" @click="reset">
        <ChoiceIcon name="reset" /> Reset
      </button>
    </div>
    <a v-for="(group, key) in groups" :key="key" :href="withBase(group.link)">
      <ChoiceIcon :name="group.icon" />
      <span>
        {{ group.title }}
        <strong>{{ group.options[state.selected[key]] }}</strong>
      </span>
      <ChoiceIcon name="right" />
    </a>
    <p>These choices change the examples in this tab only.</p>
  </section>
</template>

<style scoped>
.choice-summary {
  margin: 0 0 22px;
  font-size: 14px;
  line-height: 1.35;
  color: var(--vp-c-text-2);
}
.heading,
button,
a {
  display: flex;
  gap: 8px;
  align-items: center;
}
.heading {
  justify-content: space-between;
  font-size: 16px;
}
strong {
  display: block;
  color: var(--vp-c-text-1);
  font-weight: 665;
}
button {
  padding: 7px 2px;
  font-size: 13px;
  gap: 4px;
  color: var(--vp-c-brand-1);
}
a {
  padding: 8px 2px;
  font-size: 13px;
  border-bottom: 1px solid var(--vp-c-divider);
}
a strong {
  font-size: 14px;
}
a svg:last-child {
  margin-left: auto;
  color: var(--vp-c-brand-1);
}
a:hover strong,
button:hover {
  text-decoration: underline;
  text-underline-offset: 3px;
}
p {
  font-size: 13px;
  line-height: 1.45;
  margin: 10px 0 0;
}
</style>
