import DefaultTheme from "vitepress/theme-without-fonts";
import type { Theme } from "vitepress";
import FrameworkPortrait from "./FrameworkPortrait.vue";
import ExampleSwitch from "./ExampleSwitch.vue";
import Landing from "./Landing.vue";
import Layout from "./Layout.vue";
import "./custom.css";
import "./guide.css";

export default {
  extends: DefaultTheme,
  Layout,
  enhanceApp({ app }) {
    app.component("FrameworkPortrait", FrameworkPortrait);
    app.component("ExampleSwitch", ExampleSwitch);
    app.component("Landing", Landing);
  },
} satisfies Theme;
