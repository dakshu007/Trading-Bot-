"use client";

import { useEffect, useRef } from "react";

/* ------------------------------------------------------------------------------------------------
 * Hero scene, drawn procedurally (no image assets): a point-cloud terrain lit by a vertical beam,
 * a backlit candlestick standing where the beam lands, drifting embers and a slow light pulse
 * that sweeps outward across the ground. Deterministic (seeded) layout; motion is decorative and
 * stops under prefers-reduced-motion, when the tab is hidden, or when the hero is off-screen.
 * ---------------------------------------------------------------------------------------------- */

const SEED = 0x5eed;

function mulberry32(a: number) {
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Small seeded value-noise for the terrain height field. */
function makeNoise(rand: () => number) {
  const P = 256;
  const vals = new Float32Array(P * P);
  for (let i = 0; i < vals.length; i++) vals[i] = rand();
  const at = (ix: number, iz: number) => vals[(((iz % P) + P) % P) * P + (((ix % P) + P) % P)]!;
  const smooth = (t: number) => t * t * (3 - 2 * t);
  const noise = (x: number, z: number) => {
    const ix = Math.floor(x);
    const iz = Math.floor(z);
    const fx = smooth(x - ix);
    const fz = smooth(z - iz);
    const a = at(ix, iz) + (at(ix + 1, iz) - at(ix, iz)) * fx;
    const b = at(ix, iz + 1) + (at(ix + 1, iz + 1) - at(ix, iz + 1)) * fx;
    return a + (b - a) * fz;
  };
  // Ridged fbm: rocky, broken ground rather than soft hills.
  return (x: number, z: number) => {
    let sum = 0;
    let amp = 0.55;
    let freq = 0.42;
    for (let o = 0; o < 4; o++) {
      const n = 1 - Math.abs(noise(x * freq, z * freq) * 2 - 1);
      sum += n * n * amp;
      amp *= 0.5;
      freq *= 2.1;
    }
    return sum;
  };
}

const Z_NEAR = 2.2;
const Z_FAR = 46;
const Z_BASE = 9; // depth where the beam lands
const CAM_H = 1.65;

interface World {
  n: number;
  u: Float32Array; // lateral position as a fraction of the visible width at that depth
  z: Float32Array;
  h: Float32Array;
  lit: Float32Array; // static light (beam pool, slope, fog)
  warm: Float32Array; // 0..1 how much beam light vs ambient
  dist: Float32Array; // ground distance to the beam base, for the pulse ring
  spark: Float32Array; // twinkle amplitude (0 for most points)
  phase: Float32Array;
  baseH: number; // ground height where the beam lands
}

function buildWorld(count: number): World {
  const rand = mulberry32(SEED);
  const fbm = makeNoise(rand);
  const height = (x: number, z: number) => {
    const dx = x;
    const dz = z - Z_BASE;
    const mound = 0.95 * Math.exp(-(dx * dx + dz * dz) / (2 * 2.3 * 2.3));
    return fbm(x + 40, z + 40) * 1.35 + mound;
  };
  const w: World = {
    n: count,
    u: new Float32Array(count),
    z: new Float32Array(count),
    h: new Float32Array(count),
    lit: new Float32Array(count),
    warm: new Float32Array(count),
    dist: new Float32Array(count),
    spark: new Float32Array(count),
    phase: new Float32Array(count),
    baseH: height(0, Z_BASE),
  };
  const spread = 0.95; // world-x half-width per unit depth
  for (let i = 0; i < count; i++) {
    // log-uniform depth: denser toward the horizon, like a real ground plane
    const r = rand();
    const z = Z_NEAR * Math.pow(Z_FAR / Z_NEAR, Math.pow(r, 0.85));
    const u = rand() * 2.3 - 1.15;
    const x = u * spread * z;
    const h = height(x, z);
    // slope lighting from a light hanging above the beam base
    const e = 0.08;
    const nx = height(x - e, z) - height(x + e, z);
    const nz = height(x, z - e) - height(x, z + e);
    const ny = 2 * e;
    const nl = Math.hypot(nx, ny, nz);
    const lx = -x;
    const ly = 6 - h;
    const lz = Z_BASE - z;
    const ll = Math.hypot(lx, ly, lz);
    const diffuse = Math.max(0, (nx * lx + ny * ly + nz * lz) / (nl * ll));
    const d = Math.hypot(x, z - Z_BASE);
    const pool = Math.exp(-(d * d) / (2 * 2.5 * 2.5));
    const spill = Math.exp(-(d * d) / (2 * 8.5 * 8.5));
    const fog = 1 - smoothstep(Z_FAR * 0.45, Z_FAR, z);
    const nearDim = 0.25 + 0.75 * smoothstep(Z_NEAR, Z_NEAR + 4, z);
    const ambient = 0.09 + 0.08 * diffuse;
    w.u[i] = u;
    w.z[i] = z;
    w.h[i] = h;
    w.lit[i] = (ambient + pool * (0.45 + 0.85 * diffuse) + spill * 0.4 * (0.25 + 0.75 * diffuse)) * fog * nearDim;
    w.warm[i] = Math.min(1, pool * 1.15 + spill * 0.5);
    w.dist[i] = d;
    w.spark[i] = rand() < 0.055 ? 0.55 + rand() * 0.6 : 0;
    w.phase[i] = rand() * Math.PI * 2;
  }
  return w;
}

function smoothstep(a: number, b: number, x: number) {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
}

/* Colour buckets: brightness levels x three temperatures (cool ambient, ember orange, white-hot). */
const LEVELS = 18;
const TEMPS = 3;
const TEMP_RGB: [number, number, number][] = [
  [196, 200, 210],
  [255, 138, 72],
  [255, 232, 212],
];
const STYLES: string[] = [];
for (let t = 0; t < TEMPS; t++) {
  for (let l = 0; l < LEVELS; l++) {
    const a = Math.pow((l + 1) / LEVELS, 1.15);
    const [r, g, b] = TEMP_RGB[t]!;
    STYLES.push(`rgba(${r},${g},${b},${a.toFixed(3)})`);
  }
}

interface Ember {
  x: number;
  life: number;
  age: number;
  size: number;
  sway: number;
}

export function EmberScene({
  className,
  beamX = 0.57,
  anchorId,
}: {
  className?: string;
  beamX?: number;
  /** On narrow screens, the element whose box the beam base should sit in. */
  anchorId?: string;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  const bgRef = useRef<HTMLCanvasElement>(null);
  const wrapRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    const bg = bgRef.current;
    const wrap = wrapRef.current;
    if (!canvas || !bg || !wrap) return;
    const ctx = canvas.getContext("2d");
    const bctx = bg.getContext("2d");
    if (!ctx || !bctx) return;
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const rand = mulberry32(SEED ^ 0xbeef);

    let W = 0;
    let H = 0;
    let dpr = 1;
    let world: World | null = null;
    let order = new Int32Array(0);
    let bucket = new Uint16Array(0);
    let stride = 1; // adaptive quality: draw every Nth point on slow devices
    let frames = 0;
    let lastNow = 0;
    let slowEma = 16;
    let lastShift = NaN;
    let raf = 0;
    let running = false;
    let visible = true;
    let camX = 0;
    let anchorY: number | null = null;
    let targetCamX = 0;
    const start = performance.now();
    const embers: Ember[] = Array.from({ length: 46 }, () => ({
      x: rand() - 0.5,
      life: 6 + rand() * 7,
      age: rand() * 12,
      size: 0.6 + rand() * 1.3,
      sway: rand() * Math.PI * 2,
    }));

    const layout = () => {
      const mobile = W < 768;
      const horizon = mobile && anchorY !== null ? anchorY : H * (mobile ? 0.56 : 0.5);
      const f = ((H - horizon) * Z_NEAR) / CAM_H;
      const cx = W * (mobile ? 0.76 : beamX);
      const spreadPx = (W * 0.62) / 0.95; // screen px per unit of u (u spans ±1.15)
      return { horizon, f, cx, spreadPx, mobile };
    };

    /** Glow, beam and light pool: static, half resolution, redrawn only on resize. CSS animates its opacity. */
    const drawLight = () => {
      if (!world) return;
      const L = layout();
      const k = 0.5;
      bg.width = Math.max(1, Math.round(W * k));
      bg.height = Math.max(1, Math.round(H * k));
      const g = bctx;
      g.setTransform(k, 0, 0, k, 0, 0);
      g.clearRect(0, 0, W, H);
      const bx = L.cx;
      const by = L.horizon + ((CAM_H - world.baseH) * L.f) / Z_BASE;
      g.globalCompositeOperation = "lighter";
      const glow = g.createRadialGradient(bx, by * 0.55, 0, bx, by * 0.55, Math.max(W, H) * 0.42);
      glow.addColorStop(0, "rgba(255,96,28,0.34)");
      glow.addColorStop(0.45, "rgba(255,70,14,0.13)");
      glow.addColorStop(1, "rgba(255,60,10,0)");
      g.fillStyle = glow;
      g.fillRect(0, 0, W, H);
      // beam column: horizontal profile, masked vertically
      const bw = Math.max(80, W * (L.mobile ? 0.2 : 0.1));
      const col = document.createElement("canvas");
      col.width = Math.ceil(bw * 2 * k);
      col.height = Math.ceil((by + 4) * k);
      const c = col.getContext("2d");
      if (c) {
        const hg = c.createLinearGradient(0, 0, col.width, 0);
        hg.addColorStop(0, "rgba(255,70,10,0)");
        hg.addColorStop(0.22, "rgba(255,72,12,0.18)");
        hg.addColorStop(0.36, "rgba(255,98,32,0.55)");
        hg.addColorStop(0.46, "rgba(255,150,90,0.85)");
        hg.addColorStop(0.5, "rgba(255,222,196,0.95)");
        hg.addColorStop(0.54, "rgba(255,150,90,0.85)");
        hg.addColorStop(0.64, "rgba(255,98,32,0.55)");
        hg.addColorStop(0.78, "rgba(255,72,12,0.18)");
        hg.addColorStop(1, "rgba(255,70,10,0)");
        c.fillStyle = hg;
        c.fillRect(0, 0, col.width, col.height);
        c.globalCompositeOperation = "destination-in";
        const vg = c.createLinearGradient(0, 0, 0, col.height);
        vg.addColorStop(0, "rgba(0,0,0,0.55)");
        vg.addColorStop(0.18, "rgba(0,0,0,0.95)");
        vg.addColorStop(0.7, "rgba(0,0,0,0.85)");
        vg.addColorStop(0.94, "rgba(0,0,0,1)");
        vg.addColorStop(1, "rgba(0,0,0,0)");
        c.fillStyle = vg;
        c.fillRect(0, 0, col.width, col.height);
        g.drawImage(col, bx - bw, 0, bw * 2, by + 4);
      }
      // light pool where it lands
      g.save();
      g.translate(bx, by);
      g.scale(1, 0.22);
      const r = W * 0.16;
      const pool = g.createRadialGradient(0, 0, 0, 0, 0, r);
      pool.addColorStop(0, "rgba(255,226,200,0.55)");
      pool.addColorStop(0.25, "rgba(255,130,60,0.22)");
      pool.addColorStop(1, "rgba(255,90,20,0)");
      g.fillStyle = pool;
      g.fillRect(-r, -r, r * 2, r * 2);
      g.restore();
      g.globalCompositeOperation = "source-over";
    };

    const resize = () => {
      const rect = wrap.getBoundingClientRect();
      W = Math.max(1, rect.width);
      H = Math.max(1, rect.height);
      dpr = Math.min(1.5, window.devicePixelRatio || 1);
      const anchor = anchorId ? document.getElementById(anchorId) : null;
      if (anchor && W < 768) {
        const a = anchor.getBoundingClientRect();
        anchorY = a.top - rect.top + a.height * 0.86;
      } else anchorY = null;
      canvas.width = Math.round(W * dpr);
      canvas.height = Math.round(H * dpr);
      const count = Math.round(Math.min(24000, Math.max(7000, (W * H) / 52)));
      if (!world || world.n !== count) {
        world = buildWorld(count);
        order = new Int32Array(count);
        bucket = new Uint16Array(count);
      }
      drawLight();
      lastShift = NaN;
      if (!running) draw(reduce ? 2.2 : (performance.now() - start) / 1000);
    };

    const counts = new Int32Array(LEVELS * TEMPS + 1);
    const offs = new Int32Array(LEVELS * TEMPS + 1);

    const draw = (t: number) => {
      if (!world) return;
      const L = layout();
      camX += (targetCamX - camX) * 0.04;
      const cw = canvas.width;
      const ch = canvas.height;
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(0, 0, cw, ch);

      const baseH = world.baseH;
      const bx = (L.cx - (camX * L.f) / Z_BASE) * dpr;
      const by = (L.horizon + ((CAM_H - baseH) * L.f) / Z_BASE) * dpr;
      const breathe = reduce ? 1 : 0.9 + 0.1 * Math.sin(t * 0.9) + 0.03 * Math.sin(t * 3.7);

      // glow, beam and pool live on the static background layer; only follow the parallax here
      const shift = -(camX * L.f) / Z_BASE;
      if (Math.abs(shift - lastShift) > 0.2 || Number.isNaN(lastShift)) {
        bg.style.transform = `translate3d(${shift.toFixed(1)}px,0,0)`;
        lastShift = shift;
      }

      // 4. terrain points, bucketed by colour so fillStyle changes ~54 times per frame
      const n = world.n;
      const pulsePeriod = 6.5;
      const pt = reduce ? -1 : t % pulsePeriod;
      const ringR = pt >= 0 && pt < 3.6 ? (pt / 3.6) * 13 : -100;
      const ringA = pt >= 0 && pt < 3.6 ? 1 - pt / 3.6 : 0;
      counts.fill(0);
      for (let i = 0; i < n; i++) {
        let b = world.lit[i]!;
        const sp = world.spark[i]!;
        if (sp > 0 && !reduce) {
          const s = 0.5 + 0.5 * Math.sin(t * 1.7 + world.phase[i]!);
          b += sp * s * s * s * s * s * s;
        } else if (sp > 0) {
          b += sp * 0.25;
        }
        let warm = world.warm[i]!;
        if (ringA > 0) {
          const dr = world.dist[i]! - ringR;
          const ring = ringA * Math.exp(-(dr * dr) / (2 * 0.32 * 0.32));
          b += ring * 0.55 * Math.min(1, world.lit[i]! * 4 + 0.25);
          warm = Math.max(warm, ring * 0.6);
        }
        let level = Math.floor(b * LEVELS);
        if (level <= 0) {
          bucket[i] = LEVELS * TEMPS; // skip
          counts[LEVELS * TEMPS]!++;
          continue;
        }
        if (level >= LEVELS) level = LEVELS - 1;
        const temp = warm > 0.62 ? 2 : warm > 0.16 ? 1 : 0;
        const k = temp * LEVELS + level;
        bucket[i] = k;
        counts[k]!++;
      }
      let acc = 0;
      for (let k = 0; k <= LEVELS * TEMPS; k++) {
        offs[k] = acc;
        acc += counts[k]!;
      }
      for (let i = 0; i < n; i++) order[offs[bucket[i]!]!++] = i;
      ctx.globalCompositeOperation = "lighter";
      let idx = 0;
      for (let k = 0; k < LEVELS * TEMPS; k++) {
        const c = counts[k]!;
        if (c === 0) continue;
        ctx.fillStyle = STYLES[k]!;
        for (let j = 0; j < c; j++) {
          const i = order[idx++]!;
          if (stride > 1 && i % stride !== 0) continue;
          const z = world.z[i]!;
          const sx = (L.cx + world.u[i]! * L.spreadPx - (camX * L.f) / z) * dpr;
          if (sx < -4 || sx > cw + 4) continue;
          const sy = (L.horizon + ((CAM_H - world.h[i]!) * L.f) / z) * dpr;
          const s = Math.min(L.mobile ? 1.7 : 2.3, Math.max(0.75, L.f / z / 58)) * dpr;
          ctx.fillRect(sx - s / 2, sy - s / 2, s, s);
        }
      }

      // 5. embers drifting up the beam
      if (!reduce) {
        ctx.fillStyle = "rgba(255,170,110,1)";
        for (const e of embers) {
          const p = ((t + e.age) % e.life) / e.life;
          const y = by - p * by * 0.95;
          const x = bx + e.x * 90 * dpr + Math.sin(t * 0.8 + e.sway) * 10 * dpr * p;
          ctx.globalAlpha = Math.sin(p * Math.PI) * 0.75;
          const s = e.size * dpr;
          ctx.fillRect(x - s / 2, y - s / 2, s, s);
        }
        ctx.globalAlpha = 1;
      }

      // 6. the candlestick monolith, backlit by the beam
      ctx.globalCompositeOperation = "source-over";
      const unit = Math.min(H, W * 1.05) * dpr;
      const bodyW = Math.max(9 * dpr, unit * 0.021);
      const bodyH = unit * 0.125;
      const wickLow = unit * 0.018;
      const wickHigh = unit * 0.04;
      const bodyTop = by - wickLow - bodyH;
      // contact shadow toward the viewer
      const shadow = ctx.createRadialGradient(bx, by + 2 * dpr, 0, bx, by + 2 * dpr, bodyW * 3);
      shadow.addColorStop(0, "rgba(0,0,0,0.75)");
      shadow.addColorStop(1, "rgba(0,0,0,0)");
      ctx.save();
      ctx.translate(bx, by + 2 * dpr);
      ctx.scale(1, 0.3);
      ctx.translate(-bx, -(by + 2 * dpr));
      ctx.fillStyle = shadow;
      ctx.fillRect(bx - bodyW * 3, by + 2 * dpr - bodyW * 3, bodyW * 6, bodyW * 6);
      ctx.restore();
      ctx.shadowColor = `rgba(255,120,48,${0.95 * breathe})`;
      ctx.shadowBlur = 22 * dpr;
      ctx.strokeStyle = "#0b0908";
      ctx.lineWidth = Math.max(1.6 * dpr, bodyW * 0.16);
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(bx, by);
      ctx.lineTo(bx, bodyTop + bodyH);
      ctx.moveTo(bx, bodyTop);
      ctx.lineTo(bx, bodyTop - wickHigh);
      ctx.stroke();
      ctx.fillStyle = "#0a0807";
      const r = bodyW * 0.18;
      ctx.beginPath();
      ctx.roundRect(bx - bodyW / 2, bodyTop, bodyW, bodyH, r);
      ctx.fill();
      ctx.shadowBlur = 0;
      // rim light on the edges
      const rim = ctx.createLinearGradient(0, bodyTop, 0, bodyTop + bodyH);
      rim.addColorStop(0, "rgba(255,214,186,0.95)");
      rim.addColorStop(1, "rgba(255,110,40,0.55)");
      ctx.strokeStyle = rim;
      ctx.lineWidth = Math.max(1, 0.9 * dpr);
      ctx.beginPath();
      ctx.roundRect(bx - bodyW / 2, bodyTop, bodyW, bodyH, r);
      ctx.stroke();
      // a faint highlight down the centre seam
      ctx.fillStyle = "rgba(255,150,90,0.08)";
      ctx.fillRect(bx - bodyW * 0.06, bodyTop + bodyH * 0.06, bodyW * 0.12, bodyH * 0.88);
      ctx.globalCompositeOperation = "source-over";
    };

    const frame = (now: number) => {
      if (lastNow) slowEma = slowEma * 0.95 + (now - lastNow) * 0.05;
      lastNow = now;
      if (++frames % 90 === 0 && slowEma > 26 && stride < 3) {
        stride++; // degrade gracefully on slow devices
        slowEma = 16;
      }
      draw((now - start) / 1000);
      raf = running ? requestAnimationFrame(frame) : 0;
    };
    const play = () => {
      if (reduce || running || !visible || document.hidden) return;
      running = true;
      lastNow = 0;
      raf = requestAnimationFrame(frame);
    };
    const pause = () => {
      running = false;
      if (raf) cancelAnimationFrame(raf);
      raf = 0;
    };

    const ro = new ResizeObserver(resize);
    ro.observe(wrap);
    const anchorEl = anchorId ? document.getElementById(anchorId) : null;
    if (anchorEl) ro.observe(anchorEl);
    resize();
    wrap.dataset.ready = "1";

    const io = new IntersectionObserver(([e]) => {
      visible = !!e?.isIntersecting;
      if (visible) play();
      else pause();
    });
    io.observe(wrap);
    const onVis = () => (document.hidden ? pause() : play());
    document.addEventListener("visibilitychange", onVis);
    const onMove = (e: PointerEvent) => {
      if (reduce || e.pointerType !== "mouse") return;
      targetCamX = (e.clientX / window.innerWidth - 0.5) * 1.4;
    };
    window.addEventListener("pointermove", onMove, { passive: true });
    play();

    return () => {
      pause();
      ro.disconnect();
      io.disconnect();
      document.removeEventListener("visibilitychange", onVis);
      window.removeEventListener("pointermove", onMove);
    };
  }, [beamX, anchorId]);

  return (
    <div
      ref={wrapRef}
      aria-hidden="true"
      className={"opacity-0 transition-opacity duration-1000 data-[ready=1]:opacity-100 " + (className ?? "")}
    >
      <canvas
        ref={bgRef}
        className="absolute inset-0 h-full w-full will-change-transform motion-safe:animate-[ember-breathe_6s_ease-in-out_infinite]"
      />
      <canvas ref={ref} className="absolute inset-0 h-full w-full" />
    </div>
  );
}
