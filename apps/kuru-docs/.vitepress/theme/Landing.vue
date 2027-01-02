<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { useData, useRoute, withBase } from "vitepress";
import { VPNavBarSearch } from "vitepress/theme-without-fonts";
import PartDrawing from "./PartDrawing.vue";
import Wordmark from "./Wordmark.vue";
import { useChoices } from "./choices";
import "./landing.css";

const { isDark } = useData();
const { state } = useChoices();
const route = useRoute();
const source = "https://github.com/replygirl/kuru";
const install = withBase("/guide/installation");
const guide = withBase("/guide/first-conversation");
const modes = withBase("/concepts/frameworks");
const workshop = withBase("/reference/authored-modes");
const keys = withBase("/reference/commands#terminal-keys");

// Keep the complete overview in the static export. A deep link or search
// result must also reveal its destination before VitePress scrolls to it.
const expanded = ref(true);
const linksToOverview = (hash: string) => !!hash && hash !== "#VPContent";
onMounted(() => {
  expanded.value = linksToOverview(route.hash);
});
watch(
  () => route.hash,
  (hash) => {
    if (linksToOverview(hash)) expanded.value = true;
  },
);
</script>

<template>
  <div class="Layout landing">
    <a class="VPSkipLink visually-hidden" href="#VPContent">Skip to content</a>
    <header>
      <a :href="withBase('/')"><Wordmark /></a>
      <div class="preferences">
        <VPNavBarSearch />
        <button
          type="button"
          role="switch"
          aria-label="Dark theme"
          :aria-checked="isDark"
          :title="isDark ? 'Switch to light theme' : 'Switch to dark theme'"
          @click="isDark = !isDark"
        >
          <span class="vpi-sun" aria-hidden="true"></span>
          <span class="vpi-moon" aria-hidden="true"></span>
        </button>
      </div>
      <nav aria-label="Primary">
        <a :href="install" class="install-link">Install</a>
        <a :href="modes" class="extra">Modes</a>
        <a :href="keys" class="extra">Keys</a>
        <a :href="source" target="_blank" rel="noopener noreferrer" class="source"
          >GitHub <span aria-hidden="true">↗</span></a
        >
        <a :href="guide" class="install">Get started</a>
      </nav>
    </header>

    <main id="VPContent" tabindex="-1">
      <div class="visually-hidden" role="status">{{ state.announcement }}</div>
      <div class="intro">
        <h1>A harness for <span>composite agents</span></h1>
        <div class="lead">
          <p>
            You talk to one agent in your terminal. Its parts work as peers. They can use tools, ask
            each other for help and reply alone or together.
          </p>
          <p>Choose a mode or write your own to decide how the parts interact.</p>
        </div>
      </div>

      <figure
        class="exchange"
        role="img"
        aria-label="In this IFS example, Restorer asks Guardian for help. Guardian reads parts.md and modes.md. They agree on a joint reply."
      >
        <PartDrawing mode="exchange" />
        <span class="label restorer"
          ><i></i><span><b>Restorer</b><small>Asks for help</small></span></span
        >
        <span class="label guardian"
          ><i></i><span><b>Guardian</b><small>Reads both files</small></span></span
        >
        <span class="label parts"
          ><i></i><span><b>parts.md</b></span></span
        >
        <span class="label modes"
          ><i></i><span><b>modes.md</b></span></span
        >
        <span class="label reply"
          ><i></i><span><b>Joint reply</b><small>IFS mode</small></span></span
        >
      </figure>

      <div class="actions">
        <a class="primary" :href="guide">Get started <span aria-hidden="true">→</span></a>
        <a class="more" :href="withBase('/guide/everyday-use#see-who-replied')"
          >See the joint reply <span aria-hidden="true">↗</span></a
        >
        <div class="install-command vp-doc"><slot name="install" /></div>
      </div>

      <div class="features">
        <section>
          <PartDrawing mode="transactional" />
          <h2>What’s a part?</h2>
          <div>
            <p>
              Each part has its own instructions and history. One part can ask another for help
              without sharing its entire history.
            </p>
            <a class="more" :href="guide">Get started <span aria-hidden="true">→</span></a>
          </div>
        </section>
        <section>
          <PartDrawing mode="ifs" />
          <h2>What does a mode change?</h2>
          <div>
            <p>
              A mode defines the parts, what each can see and who can answer. You can switch modes
              without changing the model.
            </p>
            <a class="more" :href="modes">Compare modes <span aria-hidden="true">→</span></a>
          </div>
        </section>
        <section>
          <PartDrawing mode="workshop" />
          <h2>Can I write my own mode?</h2>
          <div>
            <p>
              Yes. The built-in modes draw on psychological frameworks. You can define your own
              roles and rules in TOML or combine existing modes.
            </p>
            <a class="more" :href="workshop">Write a mode <span aria-hidden="true">→</span></a>
          </div>
        </section>
      </div>
    </main>

    <footer>
      <a :href="withBase('/')"><Wordmark /></a>
      <nav aria-label="Project">
        <a :href="guide">Get started</a>
        <a :href="workshop">Write a mode</a>
        <a :href="keys">Keyboard reference</a>
        <button
          type="button"
          :aria-expanded="expanded"
          aria-controls="overview"
          @click="expanded = !expanded"
        >
          Documentation <span aria-hidden="true">{{ expanded ? "↑" : "↓" }}</span>
        </button>
        <a :href="source" target="_blank" rel="noopener noreferrer"
          >GitHub <span aria-hidden="true">↗</span></a
        >
      </nav>
    </footer>
    <section id="overview" class="vp-doc" v-show="expanded" aria-label="Documentation">
      <slot />
      <p>Kuru · MIT licensed</p>
    </section>
  </div>
</template>
