import { inject, nextTick, onMounted, provide, reactive, watch, type InjectionKey } from "vue";
import type { Route } from "vitepress";

const defaults = { install: "mise", provider: "codex", scope: "user" };
export type Group = keyof typeof defaults;
type ChoiceGroup = {
  title: string;
  icon: string;
  link: string;
  options: Record<string, string>;
};

export const groups: Record<Group, ChoiceGroup> = {
  install: {
    title: "Install method",
    icon: "download",
    link: "/guide/first-conversation#install-kuru",
    options: {
      mise: "mise",
      brew: "Homebrew",
      npm: "npm",
      unix: "macOS / Linux",
      windows: "Windows",
    },
  },
  provider: {
    title: "Provider",
    icon: "link",
    link: "/guide/first-conversation#connect-a-provider",
    options: {
      codex: "ChatGPT",
      responses: "OpenAI API",
      anthropic: "Anthropic",
      compatible: "Compatible server",
    },
  },
  scope: {
    title: "Config scope",
    icon: "setting",
    link: "/reference/configuration#save-your-defaults",
    options: { user: "User", project: "Project", local: "Local" },
  },
};

const groupNames = Object.keys(groups) as Group[];
const storageKey = "kuru.docs.";

export function createChoices(browser?: Pick<Window, "sessionStorage" | "location" | "history">) {
  const state = reactive({
    selected: { ...defaults },
    ready: false,
    controls: 0,
    announcement: "",
  });

  function remember(group: Group, value: string) {
    if (!Object.hasOwn(groups[group].options, value)) return false;
    state.selected[group] = value;
    try {
      browser?.sessionStorage.setItem(storageKey + group, value);
    } catch {
      // Private browsing can deny storage. The current page still works.
    }
    return true;
  }

  // A direct link can seed a choice. Discard that override when the reader
  // changes it, so reloading after a reset cannot reinstate the old choice.
  function clearOverrides(names: Group[]) {
    if (!browser?.location.search) return;
    const url = new URL(browser.location.href);
    for (const name of names) url.searchParams.delete(name);
    if (url.href !== browser.location.href) {
      try {
        browser.history.replaceState(browser.history.state, "", url);
      } catch {
        // Embedded previews can also disallow history changes.
      }
    }
  }

  function select(group: Group, value: string) {
    if (!remember(group, value)) return;
    clearOverrides([group]);
    state.announcement = `Examples updated for ${groups[group].options[value]}.`;
  }

  function reset() {
    for (const group of groupNames) remember(group, defaults[group]);
    clearOverrides(groupNames);
    state.announcement = "Restored mise, ChatGPT and user configuration examples.";
  }

  function restore(query: string) {
    const params = new URLSearchParams(query);
    for (const group of groupNames) {
      if (!state.ready) {
        try {
          const value = browser?.sessionStorage.getItem(storageKey + group);
          if (value && Object.hasOwn(groups[group].options, value)) state.selected[group] = value;
        } catch {
          // No storage is required to read the guide.
        }
      }
      const linked = params.get(group);
      if (linked) remember(group, linked);
    }
    state.ready = true;
  }

  return { state, select, reset, restore };
}

const key: InjectionKey<ReturnType<typeof createChoices>> = Symbol("documentation choices");

export function provideChoices(route: Route) {
  // One instance per app. Keep SSR and hydration on the same static alternatives.
  const choices = createChoices(typeof window === "undefined" ? undefined : window);
  provide(key, choices);
  onMounted(() => {
    watch(() => route.query, choices.restore, { immediate: true });

    // The browser may already have followed a fragment in the static page,
    // where every alternative is expanded. Restore it after the first render.
    if (route.hash && choices.state.controls) {
      nextTick(() => document.getElementById(route.hash.slice(1))?.scrollIntoView());
    }
  });
  return choices.state;
}

export function useChoices() {
  return inject(key)!;
}
