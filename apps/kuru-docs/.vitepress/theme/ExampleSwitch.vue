<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, useId } from "vue";
import { groups, useChoices, type Group } from "./choices";
import ChoiceIcon from "./ChoiceIcon.vue";

const props = defineProps<{ kind: Group; follow?: boolean }>();
const { state, select } = useChoices();
const group = computed(() => groups[props.kind]);
const name = useId();

// An earlier example on this page can grow when the same choice changes
// here. Account for any movement the browser's scroll anchoring missed.
async function change(event: Event, value: string) {
  const radio = event.currentTarget as HTMLInputElement;
  const top = radio.getBoundingClientRect().top;
  select(props.kind, value);
  if (top < 0 || top > window.innerHeight) return;
  await nextTick();
  const shift = radio.getBoundingClientRect().top - top;
  if (Math.abs(shift) > 1) window.scrollBy({ top: shift, behavior: "instant" });
}

onMounted(() => {
  if (!props.follow) state.controls++;
});
onUnmounted(() => {
  if (!props.follow) state.controls--;
});
</script>

<template>
  <div class="example-switch" :data-choices="kind">
    <fieldset v-if="state.ready && !follow">
      <legend class="visually-hidden">{{ group.title }}</legend>
      <div class="options">
        <label v-for="(label, value) in group.options" :key="value">
          <input
            type="radio"
            :name="name"
            :value="value"
            :aria-controls="`${name}-${value}`"
            :checked="state.selected[kind] === value"
            @change="change($event, value)"
          />
          <span><ChoiceIcon :name="value" />{{ label }}</span>
        </label>
      </div>
    </fieldset>
    <template v-for="(label, value) in group.options" :key="value">
      <div
        v-if="$slots[value]"
        v-show="!state.ready || state.selected[kind] === value"
        :id="`${name}-${value}`"
        :data-example="value"
      >
        <strong v-if="!state.ready">{{ label }}</strong>
        <slot :name="value" />
      </div>
    </template>
  </div>
</template>

<style scoped>
.example-switch {
  min-width: 0;
  container-type: inline-size;
}
fieldset {
  padding: 0;
  border: 0;
  min-width: 0;
  margin: 12px 0 15px;
}
.options {
  display: flex;
  gap: 0 clamp(16px, 4cqw, 32px);
  flex-wrap: wrap;
  border-bottom: 1px solid var(--vp-c-divider);
}
label {
  position: relative;
  display: flex;
  min-width: 0;
  cursor: pointer;
}
input {
  position: absolute;
  inset: 50% auto auto 50%;
  width: 1px;
  height: 1px;
  margin: 0;
  opacity: 0;
}
span {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-bottom: -1px;
  min-height: 45px;
  padding-block: 8px;
  font-size: 15px;
  line-height: 1.25;
  font-weight: 615;
  color: var(--vp-c-text-2);
  border-bottom: 2px solid transparent;
}
input:checked + span {
  color: var(--vp-c-brand-1);
  border-color: currentColor;
  font-weight: 700;
}
label:hover span {
  color: var(--vp-c-brand-1);
}
/* WebKit moves focus between radios with the arrow keys without always
   keeping :focus-visible on the newly selected input. */
input:focus + span {
  outline: 2px solid var(--vp-c-brand-1);
  outline-offset: 2px;
}
@container (max-width: 590px) {
  .options {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 7px;
    border: 0;
  }
  [data-choices="install"] > fieldset .options {
    grid-template-columns: repeat(6, minmax(0, 1fr));
  }
  [data-choices="install"] > fieldset label {
    grid-column: span 2;
  }
  [data-choices="install"] > fieldset label:nth-child(n + 4) {
    grid-column: span 3;
  }
  [data-choices="provider"] > fieldset .options {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.25fr);
  }
  span {
    width: 100%;
    justify-content: center;
    margin: 0;
    min-height: 43px;
    padding-inline: 4px;
    font-size: 14px;
    gap: 5px;
    text-align: center;
    border: 1px solid var(--vp-c-border);
    border-radius: 5px;
  }
  input:checked + span {
    box-shadow: inset 0 0 0 0.5px currentColor;
    background: var(--vp-c-brand-soft);
  }
}
@container (max-width: 340px) {
  svg {
    display: none;
  }
  span {
    font-size: 13px;
  }
}
@media (forced-colors: active) {
  input:checked + span {
    text-decoration: underline;
  }
}
</style>
