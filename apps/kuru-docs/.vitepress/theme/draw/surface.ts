export type Color = [number, number, number];
export type Point = [number, number];
export type Paint = (seconds: number) => void;

export const { PI, abs, cos, exp, floor, max, min, round, sin } = Math;
export const TAU = 2 * PI;
export const clamp = (x: number, low = 0, high = 1) => max(low, min(high, x));
export const smooth = (x: number) => clamp(x) ** 2 * (3 - 2 * clamp(x));
export const bell = (x: number, width: number) => exp(-((x / width) ** 2));
export const mix = (a: Color, b: Color, u: number): Color => [
  a[0] + (b[0] - a[0]) * u,
  a[1] + (b[1] - a[1]) * u,
  a[2] + (b[2] - a[2]) * u,
];
export const rgba = (c: Color, alpha: number) =>
  `rgba(${round(c[0])},${round(c[1])},${round(c[2])},${alpha})`;

// Read the same opaque hex role colors as the labels, only on layout or theme changes.
function palette(canvas: HTMLCanvasElement) {
  const style = getComputedStyle(canvas);
  function color(name: string): Color {
    const hex = style
      .getPropertyValue("--" + name)
      .trim()
      .slice(1);
    const value = parseInt(hex.length === 3 ? hex.replace(/./g, "$&$&") : hex, 16);
    return [value >> 16, (value >> 8) & 255, value & 255];
  }
  return {
    text: color("vp-c-text-1"),
    key: color("vp-c-brand-1"),
    violet: color("kuru-art"),
    lime: color("kuru-lime"),
    lilac: color("kuru-lilac"),
    rose: color("kuru-rose"),
    blue: color("kuru-blue"),
    gold: color("kuru-gold"),
    mint: color("kuru-mint"),
  };
}

export function surface(canvas: HTMLCanvasElement, dark: boolean, scale: number) {
  const width = canvas.clientWidth,
    height = canvas.clientHeight;
  const ctx = canvas.getContext("2d");
  if (!ctx || !width || !height) return;
  const ratio = min(scale, 2800 / width);
  canvas.width = round(width * ratio);
  canvas.height = round(height * ratio);
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  return { ctx, width, height, dark, colors: palette(canvas) };
}
export type Surface = NonNullable<ReturnType<typeof surface>>;

export function glow(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  rx: number,
  ry: number,
  color: Color,
  opacity: number,
  angle = 0,
) {
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(angle);
  ctx.scale(rx, ry);
  const gradient = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
  gradient.addColorStop(0, rgba(color, opacity));
  gradient.addColorStop(0.4, rgba(color, 0.45 * opacity));
  gradient.addColorStop(0.73, rgba(color, 0.13 * opacity));
  gradient.addColorStop(1, rgba(color, 0));
  ctx.fillStyle = gradient;
  ctx.fillRect(-1, -1, 2, 2);
  ctx.restore();
}

// Group like dots into one fill per color and shape. Retain the buffers across frames.
export function dots(
  ctx: CanvasRenderingContext2D,
  circle: boolean,
  fill: string,
  points: number[],
) {
  if (!points.length) return;
  ctx.fillStyle = fill;
  ctx.beginPath();
  for (let i = 0; i < points.length; i += 3) {
    const x = points[i],
      y = points[i + 1],
      radius = points[i + 2];
    if (circle) {
      ctx.moveTo(x + radius, y);
      ctx.arc(x, y, radius, 0, TAU);
    } else ctx.rect(x - radius, y - radius, radius * 2, radius * 2);
  }
  ctx.fill();
  points.length = 0;
}
