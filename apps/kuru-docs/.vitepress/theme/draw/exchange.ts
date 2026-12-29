import {
  PI,
  TAU,
  abs,
  bell,
  clamp,
  cos,
  dots,
  floor,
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
  type Point,
  type Surface,
} from "./surface";

type Label = { x: number; y: number; rx: number; ry: number };

// Anchor the drawing to the actual label boxes, including after a font load or
// media query change. Animation never needs to measure or reposition text.
function geometry(canvas: HTMLCanvasElement) {
  const box = canvas.getBoundingClientRect();
  const points: Point[] = [],
    labels: Label[] = [];
  for (const node of canvas.parentElement!.querySelectorAll(".label")) {
    const port = node.querySelector("i")!.getBoundingClientRect();
    const text = node.querySelector("span")!.getBoundingClientRect();
    points.push([
      (port.x - box.x + port.width / 2) / box.width,
      (port.y - box.y + port.height / 2) / box.height,
    ]);
    labels.push({
      x: text.x - box.x + text.width / 2,
      y: text.y - box.y + text.height / 2,
      rx: text.width / 2,
      ry: text.height / 2,
    });
  }
  return { points, labels };
}

function clearLabels(ctx: CanvasRenderingContext2D, labels: Label[]) {
  ctx.globalCompositeOperation = "destination-out";
  for (const { x, y, rx, ry } of labels) {
    ctx.save();
    ctx.translate(x, y);
    ctx.scale(rx * 1.82, ry * 2.48);
    const fade = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
    fade.addColorStop(0, "rgba(0,0,0,.84)");
    fade.addColorStop(0.48, "rgba(0,0,0,.63)");
    fade.addColorStop(0.75, "rgba(0,0,0,.135)");
    fade.addColorStop(1, "transparent");
    ctx.fillStyle = fade;
    ctx.fillRect(-1, -1, 2, 2);
    ctx.restore();
  }
  ctx.globalCompositeOperation = "source-over";
}

type Strand = {
  start: number;
  end: number;
  lift: number;
  twist: number;
  intensity: number;
  speed: number;
  delay: number;
  on: number;
  off: number;
};

// Restorer → Guardian, then a split at the two files and a single reply.
// Two surfaces share the approach and a lower-intensity one spans both reads.
const strands: Strand[] = [
  {
    start: 0,
    end: 1,
    lift: -0.085,
    twist: 0.177,
    intensity: 1.22,
    speed: 1,
    delay: 0,
    on: 0.001,
    off: 0.286,
  },
  {
    start: 0,
    end: 1,
    lift: 0.02,
    twist: -0.084,
    intensity: 0.53,
    speed: 0.75,
    delay: 0,
    on: 0.001,
    off: 0.286,
  },
  {
    start: 1,
    end: 2,
    lift: 0.007,
    twist: 0.182,
    intensity: 1.28,
    speed: 1,
    delay: 0.41,
    on: 0.265,
    off: 0.595,
  },
  {
    start: 2,
    end: 4,
    lift: 0.138,
    twist: -0.172,
    intensity: 1.15,
    speed: 0.93,
    delay: 0,
    on: 0.586,
    off: 0.937,
  },
  {
    start: 1,
    end: 3,
    lift: -0.114,
    twist: -0.198,
    intensity: 1.17,
    speed: 0.89,
    delay: 0,
    on: 0.265,
    off: 0.595,
  },
  {
    start: 3,
    end: 4,
    lift: -0.044,
    twist: 0.18,
    intensity: 1.28,
    speed: 1,
    delay: 0.21,
    on: 0.586,
    off: 0.937,
  },
  {
    start: 1,
    end: 4,
    lift: -0.031,
    twist: 0.243,
    intensity: 0.43,
    speed: 0.77,
    delay: 0,
    on: 0.265,
    off: 0.937,
  },
];

export function exchangeDrawing(canvas: HTMLCanvasElement, surface: Surface): Paint {
  const { ctx, width: w, height: h, dark, colors } = surface;
  const { points, labels } = geometry(canvas);
  const [start, guardian, , bottom, end] = points;
  const { gold, rose, violet, key } = colors;
  const palette = [violet, gold, rose, key];
  const portColors = [gold, rose, violet, violet, key];
  const portTimes = [0, 0.277, 0.596, 0.596, 0.937];
  const span = (end[0] - start[0]) * w;
  const pitch = clamp(span / 198, 3.08, 6.08);
  const shape = 0.642 + 0.358 * smooth((w - 430) / 454);
  const narrow = 1 - smooth((w - 480) / 420);

  // One path per pigment, dot shape and intensity. Keeping the number of
  // canvas fills independent of the window width bounds the animated work.
  const layers = Array.from({ length: palette.length * 22 }, (_, i) => ({
    circle: i % 22 < 11,
    fill: rgba(
      mix(palette[floor(i / 22)], colors.text, (i % 11) * (dark ? 0.041 : 0.013)),
      dark ? 0.939 : 0.829,
    ),
    values: [] as number[],
  }));
  function light(
    x: number,
    y: number,
    rx: number,
    ry: number,
    color: Color,
    opacity: number,
    angle = 0,
  ) {
    glow(ctx, x, y, rx, ry, color, opacity * (dark ? 1 : 0.49), angle);
  }
  function stamp(
    x: number,
    y: number,
    body: number,
    pigment: number,
    level: number,
    circle: boolean,
  ) {
    for (const label of labels) {
      const dx = abs(x - label.x) - label.rx + 4;
      if (dx >= 20) continue;
      const dy = abs(y - label.y) - label.ry + 4;
      if (dy >= 20) continue;
      body *= smooth((Math.hypot(max(0, dx), max(0, dy)) - 4) / 14);
      if (body < 0.05) return;
    }
    layers[pigment * 22 + (circle ? 0 : 11) + level].values.push(
      x,
      y,
      pitch * 0.487 * min(0.997, body),
    );
  }

  function drawStrand(path: Strand, k: number, time: number, phase: number) {
    const from = points[path.start],
      to = points[path.end];
    const x0 = from[0] * w,
      y0 = from[1] * h,
      dx = (to[0] - from[0]) * w,
      dy = to[1] - from[1];
    if (dx <= 0) return;
    const age = (phase - path.on) / (path.off - path.on);
    const live = smooth(age / 0.116) * (1 - smooth((age - 0.89) / 0.11));
    const pointer = clamp(age) * 0.78 + smooth(age) * 0.22;
    const t = time * path.speed + path.delay;
    const lift = path.lift * shape * (1 + 0.19 * sin(t * 0.4 + k * 0.83)),
      bend = cos(t * 0.52 + k * 1.02);
    const center = (u: number, wave: number) =>
      y0 +
      h *
        ((0.54 * smooth(u) + 0.46 * u) * dy +
          lift * wave +
          0.04 * sin(TAU * u) * bend * wave ** 0.71);
    const lower = path.start === 3 || path.end === 3;
    const cross = k === 6;
    const facing = path.start === 0;
    const faceSpeed = t * 0.72 + k * 0.97;
    const slope = (dy * h) / dx;
    if (live > 0.001 && k !== 1 && !cross) {
      const tint = mix(portColors[path.start], k === 0 ? gold : k === 4 ? violet : rose, pointer);
      light(
        x0 + dx * pointer,
        center(pointer, sin(PI * pointer)),
        dx * 0.295,
        h * 0.248,
        tint,
        0.28 * live,
        Math.atan(slope),
      );
    }
    const stop = round((x0 + dx) / pitch);
    for (let i = floor(x0 / pitch); i < stop; i++) {
      const x = (i + 0.5) * pitch,
        u = clamp((x - x0) / dx),
        wave = sin(PI * u);
      const rotation = PI * (u - 0.5) * 1.36 + t * 0.34 + k * 0.7;
      const width =
        h *
        path.twist *
        shape *
        wave ** (facing || cross ? 0.71 : 0.92) *
        (0.72 + 0.225 * cos(9 * u + t * 0.39 + 0.8 * k));
      const warp = 0.023 * h * wave * sin(u * 7.1 - t * 0.84 + k) * (0.66 + 0.25 * cos(rotation));
      const middle = center(u, wave) + warp;
      const turn = cos(rotation) + 0.435 * sin(rotation) * slope;
      const radius =
        pitch * (0.57 + narrow * (0.3 + 0.41 * abs(slope))) +
        abs(width) * (0.31 + 0.73 * abs(turn));
      const ridge = sin(8.25 * u - t * 0.72 + k);
      const aperture = 0.25 + 0.11 * ridge + 0.093 * sin(time * 0.52 + k);
      const travel = bell(u - pointer, 0.128) * live,
        collect = bell(u - pointer + 0.057, 0.089) * live;
      const last = round((middle + radius * 1.2) / pitch);
      for (let j = floor((middle - radius * 1.2) / pitch); j < last; j++) {
        const y = (j + 0.5) * pitch,
          q = (y - middle) / radius;
        const fold = 0.5 + 0.5 * sin(13.5 * u + t * 0.75 + q * 0.7 + k * 0.32);
        const sheen = 0.5 + 0.5 * cos(18.5 * u - t * 0.82 + k * 2 + q * 0.51);
        const front = q + 0.26 * ridge + 0.084 * cos(time * 0.61 + k * 1.71);
        const edge = abs(q + 0.081 * sin(u * 8 - time * 0.54 + q + k));
        const circle = front < 0 !== lower;
        const fade = smooth((1.11 - edge) / 0.16);
        let body = (0.422 + 0.278 * sheen + 0.218 * fold + 0.28 * travel + 0.21 * collect) * fade;
        // Gaps open as a read begins and close on its return.
        const hollow = smooth((aperture - abs(front)) / 0.12) * smooth((wave - 0.34) / 0.28);
        body *= 1 - hollow * (0.847 - 0.446 * travel);
        if (!circle && !cross) {
          const gate = u * 2 - 0.208 * time - 0.134 * q + k * 0.31;
          const dash = gate - floor(gate);
          body *=
            1 -
            (0.68 - 0.46 * travel) * smooth(dash / 0.035) * (1 - smooth((dash - 0.103) / 0.035));
        }
        body *=
          0.789 +
          0.101 * narrow +
          (0.22 - 0.07 * narrow) * cos(faceSpeed * 0.68 + u * 8.1 + q * 0.84);
        body *= clamp(0.54 + path.intensity * 0.71 * 0.63);
        if (cross) body *= 0.685 + 0.114 * narrow;
        const rim = smooth((edge - 0.68) / 0.16) * (1 - smooth((edge - 0.977) / 0.11));
        body = max(body, rim * ((cross ? 0.23 : 0.468) + 0.18 * collect + 0.093 * narrow));
        if (i % 5 === 2 && j % 3 === 0 && body < 0.059 && wave > 0.22) body = 0.128;
        if (body < 0.062) continue;
        const strength = clamp(
          0.32 * fold + 0.21 * sheen + 0.426 * travel + 0.15 * collect + (edge > 0.82 ? 0.14 : 0),
        );
        let pigment = circle ? 0 : facing ? 1 : 2;
        if (k === 1 || (k === 5 && !circle && u > 0.54 && q < -0.27)) pigment = 1;
        if ((k === 3 || k === 5) && u > 0.946 && travel > 0.55) pigment = 3;
        stamp(x, y, body, pigment, round(strength * 10), circle);
      }
    }
  }

  return (t) => {
    const phase = (t / 10.4) % 1;
    light(
      (start[0] + guardian[0]) * w * 0.5,
      (start[1] + guardian[1]) * h * 0.49,
      span * 0.26,
      h * 0.33,
      gold,
      0.13,
      -0.07,
    );
    light((guardian[0] + end[0]) * w * 0.5, h * 0.48, span * 0.49, h * 0.52, violet, 0.16, 0.04);
    light((bottom[0] + end[0]) * w * 0.5, h * 0.56, span * 0.29, h * 0.39, rose, 0.119, -0.16);
    strands.forEach((path, index) => drawStrand(path, index, t, phase));
    if (dark) ctx.globalCompositeOperation = "lighter";
    for (const { circle, fill, values } of layers) dots(ctx, circle, fill, values);
    for (const [i, point] of points.entries()) {
      const distance = phase - portTimes[i];
      const pulse = bell(distance - round(distance), 0.061);
      light(
        point[0] * w,
        point[1] * h,
        43 + 18 * pulse,
        35 + 17 * pulse,
        portColors[i],
        0.09 + 0.39 * pulse,
      );
    }
    clearLabels(ctx, labels);
  };
}
