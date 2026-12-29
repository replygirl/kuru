import {
  PI,
  TAU,
  bell,
  clamp,
  cos,
  dots,
  glow,
  max,
  min,
  mix,
  rgba,
  round,
  sin,
  smooth,
  type Color,
  type Paint,
  type Surface,
} from "./surface";

export type Mode =
  | "ifs"
  | "polyvagal"
  | "freudian"
  | "jungian"
  | "transactional"
  | "dialogical"
  | "workshop";

// Each curve samples the centre, half-height and tilt of a ribbon at a fraction
// of its length. Its color follows the part, even where two ribbons cross.
type Curve = (u: number) => [x: number, y: number, span: number, tilt: number];
type Ribbon = { color: Color; curve: Curve; progress: number; opacity: number };

function ribbons(mode: Mode, t: number, c: Surface["colors"]) {
  const progress = (t * 0.126) % 1;
  const paths: Ribbon[] = [];
  const add = (color: Color, curve: Curve, opacity = 1, travel = progress) =>
    paths.push({ color, curve, opacity, progress: travel });
  const pair = (draw: (index: number, side: number) => void) => {
    draw(0, -1);
    draw(1, 1);
  };
  switch (mode) {
    case "ifs":
      pair((i, side) =>
        add(i ? c.gold : c.rose, (u) => {
          const joint = smooth((u - 0.18) / 0.56),
            wave = sin(PI * u);
          return [
            0.035 + 0.91 * u,
            0.5 +
              side * (0.224 - 0.175 * joint) +
              0.043 * 0.44 * sin(u * 7 - t * 0.54 + i * 0.8) * wave,
            (0.039 + 0.074 * wave ** 0.72) * (1 - 0.51 * joint),
            0.44 * 0.045 * wave,
          ];
        }),
      );
      break;
    case "polyvagal":
      [c.lilac, c.blue, c.lime].forEach((color, i) =>
        add(
          color,
          (u) => {
            const angle = (u * (0.79 + 0.17 * sin(0.66 * t + i * 1.7)) - 0.5) * PI,
              radius = 0.417 - i * 0.112;
            return [
              0.48 + sin(angle) * radius,
              0.867 - cos(angle) * radius * 1.87,
              0.041 * cos(angle),
              0.024 * sin(angle),
            ];
          },
          [0.53, 0.98, 0.72][i],
        ),
      );
      break;
    case "freudian":
      [c.lilac, c.gold, c.rose].forEach((color, i) =>
        add(
          color,
          (u) => {
            const x = [0.051, 0.565, 0.93][i],
              y = [0.723, 0.121, 0.74][i];
            const length = 0.043 + 0.097 * sin(PI * u) ** 0.55,
              bend = sin(PI * u) * 0.038 * cos(PI * i * 0.5 + t * 0.74);
            return [
              x + (0.493 + 0.123 * sin(t * 0.6) - x) * u + bend,
              y + (0.54 - 0.12 * cos(t * 0.6) - y) * u + bend,
              length * (i === 1 ? 0.36 : 1),
              length * [0.15, -0.59, -0.15][i],
            ];
          },
          0.7 + 0.28 * cos(t * 0.51 + i * 2),
        ),
      );
      break;
    case "jungian":
      pair((i) =>
        add(
          i ? c.rose : c.lime,
          (u) => {
            const a = TAU * u;
            return [
              0.36 + i * 0.28 + 0.25 * cos(a),
              0.51 + 0.357 * sin(a),
              0.065 * sin(a),
              0.043 * cos(a),
            ];
          },
          0.72,
        ),
      );
      add(c.mint, (u) => [
        0.187 + 0.62 * u,
        0.839 - 0.677 * smooth(u) + 0.055 * sin(PI * u) * cos(t),
        0.043,
        0.018,
      ]);
      break;
    case "transactional":
      pair((i, side) =>
        add(
          i ? c.rose : c.lilac,
          (u) => {
            const arc = max(0, sin(PI * u)) ** 0.68;
            return [
              0.074 + 0.849 * (i ? 1 - u : u),
              0.5 + side * arc * (0.269 + 0.44 * 0.067 * sin(PI * u + t * 0.56 + i * 0.44)),
              0.03 + 0.049 * arc,
              0.028 * side * cos(PI * u),
            ];
          },
          1,
          2 * progress - i,
        ),
      );
      break;
    case "dialogical":
      [c.rose, c.gold, c.lime, c.lilac].forEach((color, i) =>
        add(
          color,
          (u) => {
            const side = i % 2 ? 1 : -1;
            return [
              0.5 + side * (0.431 - u * 0.288),
              0.5 + (i > 1 ? 1 : -1) * (0.215 - u * 0.047),
              0.068,
              0.034 * side,
            ];
          },
          i > 1 ? 0.43 : 0.92,
        ),
      );
      add(
        c.rose,
        (u) => [0.354 + 0.28 * u, 0.402 - 0.057 * (0.5 + 0.5 * sin(t * 0.56)), 0.039, 0],
        0.88,
      );
      break;
    case "workshop":
      pair((i) =>
        add(i ? c.lime : c.rose, (u) => [
          0.045 + ((i ? 0.949 : 0.611) - 0.045) * u,
          i
            ? 0.689 - 0.12 * smooth((u - 0.58) / 0.34)
            : 0.32 + 0.062 * 0.44 * sin(PI * u + t * 0.91) * sin(PI * u),
          0.069 + 0.041 * sin(PI * u) ** 0.77,
          0.017,
        ]),
      );
  }
  return paths;
}

export function modeDrawing({ ctx, width, height, colors, dark }: Surface, mode: Mode): Paint {
  const w = min(width, 3.1 * height),
    h = min(height, w * 0.44);
  const count = max(1, round((w / 3.65) * (mode === "jungian" ? 1.7 : 1)));
  const levels: number[][] = Array.from({ length: 8 }, () => []);
  return (t) => {
    ctx.save();
    ctx.translate((width - w) * 0.24, (height - h) * 0.5);
    if (dark) ctx.globalCompositeOperation = "lighter";
    const paths = ribbons(mode, t, colors);
    for (const [index, { curve, color, opacity, progress }] of paths.entries()) {
      const [x, y, span] = curve(clamp(progress));
      const edge = clamp(4.1 * min(x, 1 - x, y, 1 - y));
      glow(
        ctx,
        x * w,
        y * h,
        w * min(0.213, 0.83 * x, 0.91 * (1 - x)),
        h * min(0.433, 0.92 * y, 0.9 * (1 - y)),
        color,
        0.152 * edge,
      );
      for (let i = 0; i <= count; i++) {
        const u = i / count,
          [cx, cy, size, tilt] = curve(u);
        if (size < 0.0001) continue;
        const bright = bell(u - progress, 0.124);
        for (let j = -3; j <= 3; j++) {
          const v = j / 3;
          const pattern = 0.72 + 0.247 * cos(13.4 * u - 0.73 * t + index * 0.511 + v * 0.831);
          const spot = clamp(pattern * 0.83 + 0.407 * bright) * opacity;
          const level = min(7, round((0.52 * bright + 0.476 * spot) * 7));
          levels[level].push((cx + v * tilt * 1.13) * w, (cy + v * size * 1.13) * h, 1.87 * spot);
        }
      }
      for (const [level, points] of levels.entries()) {
        const tint = dark ? mix(color, colors.text, (0.47 * level) / 7) : color;
        dots(ctx, index % 2 === 0, rgba(tint, (0.36 + (0.57 * level) / 6) * opacity), points);
      }
      if (progress >= 0 && progress <= 1 && span > 0) {
        const size = clamp(h * 0.078, 2.8, 6.15) * smooth(min(progress, 1 - progress) * 9);
        ctx.fillStyle = rgba(mix(color, colors.text, dark ? 0.53 : 0.12), 0.98);
        ctx.fillRect(x * w - size / 2, y * h - size / 2, size, size);
      }
    }
    if (mode === "workshop") {
      const [x, y] = paths[1].curve(1);
      ctx.fillStyle = rgba(paths[1].color, 0.96);
      ctx.fillRect(x * w + 5, y * h - h * 0.137, 2, h * 0.274);
    }
    ctx.restore();
  };
}
