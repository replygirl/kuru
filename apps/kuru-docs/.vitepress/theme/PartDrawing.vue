<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from "vue";
import { useData } from "vitepress";
import { exchangeDrawing } from "./draw/exchange";
import { modeDrawing, type Mode } from "./draw/modes";
import { surface, type Paint } from "./draw/surface";

const props = defineProps<{ mode: Mode | "exchange" }>();
const { isDark } = useData();
const canvas = ref<HTMLCanvasElement>();
let dispose: (() => void) | undefined;

onMounted(() => {
  const element = canvas.value!;
  const motion = matchMedia("(prefers-reduced-motion: reduce)");
  let visible = false;
  let request = 0;
  let last = 0;
  let elapsed = 3.16;
  let paint: Paint | undefined;

  function frame(now: number) {
    request = 0;
    if (!visible || document.hidden) return;
    if (!paint) {
      const sheet = surface(element, isDark.value, props.mode === "exchange" ? 1.86 : 2);
      if (!sheet) return;
      const draw =
        props.mode === "exchange"
          ? exchangeDrawing(element, sheet)
          : modeDrawing(sheet, props.mode);
      paint = (seconds) => {
        sheet.ctx.clearRect(0, 0, sheet.width, sheet.height);
        draw(seconds);
      };
    }
    if (!last || now - last >= 30) {
      if (last) elapsed += Math.min(0.15, (now - last) / 1000);
      paint(elapsed);
      last = now;
    }
    if (!motion.matches) request = requestAnimationFrame(frame);
  }

  function refresh() {
    cancelAnimationFrame(request);
    paint = undefined;
    last = 0;
    if (visible && !document.hidden) request = requestAnimationFrame(frame);
  }

  const visibility = new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    refresh();
  });
  visibility.observe(element);
  const size = new ResizeObserver(refresh);
  size.observe(element);
  if (props.mode === "exchange") {
    for (const label of element.parentElement!.querySelectorAll(".label > span"))
      size.observe(label);
  }
  motion.addEventListener("change", refresh);
  document.addEventListener("visibilitychange", refresh);
  const stop = watch([isDark, () => props.mode], refresh, { flush: "post" });
  dispose = () => {
    stop();
    visibility.disconnect();
    size.disconnect();
    motion.removeEventListener("change", refresh);
    document.removeEventListener("visibilitychange", refresh);
    cancelAnimationFrame(request);
  };
});

onUnmounted(() => dispose?.());
</script>

<template>
  <canvas ref="canvas" class="part-drawing" aria-hidden="true"></canvas>
</template>
