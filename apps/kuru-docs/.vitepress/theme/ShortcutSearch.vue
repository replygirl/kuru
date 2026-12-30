<script setup lang="ts">
import { onMounted, ref } from "vue";
import { sectionElement } from "./guideSection";

const source = ref<HTMLDivElement>();
const input = ref<HTMLInputElement>();
const query = ref("");
const count = ref(0);
const ready = ref(false);
const results = ref<HTMLTableSectionElement>();
const entries: { row: HTMLTableRowElement; text: string }[] = [];

function normalize(text: string) {
  return text
    .toLowerCase()
    .replace(/\bcontrol\b/g, "ctrl")
    .replace(/\s*\+\s*/g, "+")
    .trim();
}

onMounted(() => {
  const keys = source.value?.querySelector("table");
  const commands = sectionElement<HTMLTableElement>("slash-commands", "table");
  for (const table of [keys, commands]) {
    if (!table?.tBodies.length) return;
    for (const row of table.tBodies[0].rows) {
      const text = Array.from(row.cells, (cell) => cell.textContent).join(" ");
      entries.push({ row, text: normalize(text) });
    }
  }
  ready.value = true;
});

function filter(value: string) {
  query.value = value;
  const term = normalize(value).replace(/\b(ctrl|alt|shift)\s+/g, "$1+");
  const words = term.split(/\s+/);
  const matches = term
    ? entries.filter(({ text }) =>
        words.every((word) =>
          /^f\d+$/.test(word) ? text.split(/\W+/).includes(word) : text.includes(word),
        ),
      )
    : [];
  // Preserve keycaps and Markdown links without treating any search text as markup.
  results.value?.replaceChildren(...matches.map(({ row }) => row.cloneNode(true)));
  count.value = matches.length;
}
</script>

<template>
  <div v-if="ready" class="shortcut-search">
    <label for="shortcut-query">Search commands and keys</label>
    <div class="query">
      <input
        ref="input"
        id="shortcut-query"
        type="search"
        autocomplete="off"
        spellcheck="false"
        placeholder="Try “queue”, “F4” or “/mode”"
        :value="query"
        @input="filter(($event.target as HTMLInputElement).value)"
        @keydown.esc.stop.prevent="filter('')"
      />
      <button
        v-if="query"
        type="button"
        @click="
          filter('');
          input?.focus();
        "
      >
        Clear
      </button>
    </div>
    <div role="status">
      <template v-if="query.trim()">
        {{
          count === 0
            ? "No matches. Try another key, command or action."
            : count === 1
              ? "1 match"
              : count + " matches"
        }}
      </template>
    </div>
    <table v-show="count" tabindex="0" aria-label="Matching keys and commands">
      <thead>
        <tr>
          <th>Key or command</th>
          <th>Action</th>
        </tr>
      </thead>
      <tbody ref="results"></tbody>
    </table>
  </div>
  <div ref="source" v-show="!query.trim()"><slot /></div>
</template>

<style scoped>
.shortcut-search {
  margin-block: 24px 16px;
}
label {
  font-size: 15px;
  font-weight: 650;
}
.query {
  display: flex;
  align-items: center;
  margin-top: 6px;
  background: var(--vp-c-bg-elv);
  border: 1px solid var(--vp-c-border);
  border-radius: 6px;
}
.query:focus-within {
  outline: 2px solid var(--vp-c-brand-1);
  outline-offset: 2px;
}
input {
  flex: 1;
  min-width: 0;
  padding: 10px 12px;
  font-size: 16px;
}
/* The whole field has a shared focus ring. */
input:focus-visible {
  outline: none;
}
input::-webkit-search-cancel-button {
  display: none;
}
button {
  padding: 10px 14px;
  color: var(--vp-c-brand-1);
  font-weight: 650;
}
button:focus-visible {
  outline: 2px solid currentColor;
}
[role="status"] {
  color: var(--vp-c-text-2);
  margin-top: 8px;
  font-size: 14px;
}
</style>
