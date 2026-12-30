import { useEffect, useRef } from 'react';

export type OrbitalVariant =
  | 'orbitalEclipse'
  | 'orbitalZenith'
  | 'orbitalTerracotta'
  | 'orbitalLunar';

export function isOrbitalTheme(theme: string | null | undefined): theme is OrbitalVariant {
  return (
    theme === 'orbitalEclipse' ||
    theme === 'orbitalZenith' ||
    theme === 'orbitalTerracotta' ||
    theme === 'orbitalLunar'
  );
}

export function isLightOrbitalTheme(theme: string | null | undefined): boolean {
  return theme === 'orbitalZenith' || theme === 'orbitalTerracotta';
}

function mulberry32(seed: number) {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function drawSphere(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number,
  baseHex: string,
  litHex: string,
  shadowHex: string,
) {
  ctx.save();
  const grad = ctx.createRadialGradient(
    x - r * 0.34,
    y - r * 0.34,
    r * 0.08,
    x,
    y,
    r,
  );
  grad.addColorStop(0, litHex);
  grad.addColorStop(0.55, baseHex);
  grad.addColorStop(1, shadowHex);
  ctx.fillStyle = grad;
  ctx.beginPath();
  ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}

function drawStippleBand(
  ctx: CanvasRenderingContext2D,
  rng: () => number,
  cx: number,
  cy: number,
  rInner: number,
  rOuter: number,
  count: number,
  palette: Array<{ color: string; weight: number }>,
  sizeMin: number,
  sizeMax: number,
  startAng = -Math.PI * 0.6,
  endAng = Math.PI * 0.6,
) {
  const totalW = palette.reduce((s, p) => s + p.weight, 0);
  const span = endAng - startAng;

  for (let i = 0; i < count; i++) {
    // Concentrate slightly near band ridges for organic planetary ring texture
    const t = rng();
    const shaped = 0.5 + 0.5 * Math.sin((t - 0.5) * Math.PI * 1.05);
    const radius = rInner + shaped * (rOuter - rInner);
    const ang = startAng + rng() * span;
    const x = cx + Math.cos(ang) * radius;
    const y = cy + Math.sin(ang) * radius;

    let pick = rng() * totalW;
    let color = palette[0].color;
    for (const p of palette) {
      pick -= p.weight;
      if (pick <= 0) {
        color = p.color;
        break;
      }
    }

    const sz = sizeMin + rng() * (sizeMax - sizeMin);
    ctx.fillStyle = color;
    ctx.globalAlpha = 0.35 + rng() * 0.58;
    ctx.beginPath();
    ctx.arc(x, y, sz, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.globalAlpha = 1;
}

function renderPaperGrain(
  ctx: CanvasRenderingContext2D,
  rng: () => number,
  w: number,
  h: number,
  light: boolean,
) {
  const dots = Math.min(4500, Math.floor((w * h) / 280));
  for (let i = 0; i < dots; i++) {
    const x = rng() * w;
    const y = rng() * h;
    ctx.fillStyle = light
      ? rng() > 0.5
        ? 'rgba(20, 24, 32, 0.045)'
        : 'rgba(255, 255, 255, 0.14)'
      : rng() > 0.45
        ? 'rgba(255, 255, 255, 0.04)'
        : 'rgba(0, 0, 0, 0.16)';
    ctx.fillRect(x, y, 1.2, 1.2);
  }
}

const orbitalBitmapCache = new Map<string, HTMLCanvasElement>();

export function OrbitalWallpaper({ variant }: { variant: OrbitalVariant }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    let rafId: number | null = null;
    let lastKey = '';

    const paint = () => {
      const parent = canvas.parentElement;
      const w = Math.max(320, parent?.clientWidth || window.innerWidth);
      const h = Math.max(240, parent?.clientHeight || window.innerHeight);
      const dpr = Math.min(1.5, window.devicePixelRatio || 1);
      const cacheKey = `${variant}:${w}x${h}@${dpr}`;
      if (cacheKey === lastKey) return;
      lastKey = cacheKey;

      const pw = Math.round(w * dpr);
      const ph = Math.round(h * dpr);
      canvas.width = pw;
      canvas.height = ph;
      canvas.style.width = `${w}px`;
      canvas.style.height = `${h}px`;

      const targetCtx = canvas.getContext('2d');
      if (!targetCtx) return;

      const cached = orbitalBitmapCache.get(cacheKey);
      if (cached) {
        targetCtx.setTransform(1, 0, 0, 1, 0, 0);
        targetCtx.drawImage(cached, 0, 0);
        return;
      }

      const offscreen = document.createElement('canvas');
      offscreen.width = pw;
      offscreen.height = ph;
      const ctx = offscreen.getContext('2d');
      if (!ctx) return;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

      const minDim = Math.min(w, h);
      const maxDim = Math.max(w, h);

      if (variant === 'orbitalZenith') {
        const rng = mulberry32(108881);
        const bg = ctx.createRadialGradient(w * 0.5, h * 0.46, 20, w * 0.5, h * 0.46, maxDim * 0.85);
        bg.addColorStop(0, '#f3f1ea');
        bg.addColorStop(1, '#e6e2d8');
        ctx.fillStyle = bg;
        ctx.fillRect(0, 0, w, h);

        renderPaperGrain(ctx, rng, w, h, true);

        const cx = w * 0.5;
        const cy = h * 0.44;
        const coreR = minDim * 0.115;

        // Outer stippled cobalt/slate/ochre rings
        drawStippleBand(
          ctx,
          rng,
          cx,
          cy,
          minDim * 0.37,
          minDim * 0.52,
          5600,
          [
            { color: '#1e3552', weight: 5 },
            { color: '#425870', weight: 3 },
            { color: '#b4532a', weight: 1 },
            { color: '#0f172a', weight: 2 },
          ],
          0.6,
          1.75,
          0,
          Math.PI * 2,
        );

        // Fine concentric vinyl ink grooves
        const grooveStart = coreR * 1.18;
        const grooveEnd = minDim * 0.365;
        const rings = 44;
        for (let i = 0; i <= rings; i++) {
          const r = grooveStart + (i / rings) * (grooveEnd - grooveStart);
          ctx.strokeStyle = i === rings ? 'rgba(15, 23, 42, 0.42)' : 'rgba(30, 41, 59, 0.22)';
          ctx.lineWidth = i === rings ? 1.1 : 0.7;
          ctx.beginPath();
          ctx.arc(cx, cy, r, 0, Math.PI * 2);
          ctx.stroke();
        }

        // Dense stippled central core
        drawStippleBand(
          ctx,
          rng,
          cx,
          cy,
          0,
          coreR,
          2400,
          [
            { color: '#1e293b', weight: 5 },
            { color: '#475569', weight: 3 },
            { color: '#94a3b8', weight: 2 },
          ],
          0.6,
          1.6,
          0,
          Math.PI * 2,
        );

        // Archival frame lines
        ctx.strokeStyle = 'rgba(30, 41, 59, 0.18)';
        ctx.lineWidth = 1;
        ctx.strokeRect(12, 12, w - 24, h - 24);
      } else if (variant === 'orbitalEclipse') {
        const rng = mulberry32(108882);
        const bg = ctx.createRadialGradient(w * 0.2, h * 0.5, 40, w * 0.5, h * 0.5, maxDim * 0.95);
        bg.addColorStop(0, '#171112');
        bg.addColorStop(0.55, '#0b0c10');
        bg.addColorStop(1, '#07080b');
        ctx.fillStyle = bg;
        ctx.fillRect(0, 0, w, h);

        renderPaperGrain(ctx, rng, w, h, false);

        const cx = -w * 0.18;
        const cy = h * 0.52;

        // Concentric fine charcoal orbital ridges
        for (let i = 0; i < 28; i++) {
          const r = maxDim * (0.28 + i * 0.024);
          ctx.strokeStyle = 'rgba(255, 255, 255, 0.035)';
          ctx.lineWidth = 0.8;
          ctx.beginPath();
          ctx.arc(cx, cy, r, -0.95, 0.95);
          ctx.stroke();
        }

        // Wide signature burnt-vermilion stipple arc
        drawStippleBand(
          ctx,
          rng,
          cx,
          cy,
          maxDim * 0.34,
          maxDim * 0.58,
          6800,
          [
            { color: '#b83e25', weight: 5 },
            { color: '#7c2516', weight: 4 },
            { color: '#e06444', weight: 2 },
            { color: '#d6d3cd', weight: 1 },
          ],
          0.6,
          1.8,
          -1.05,
          1.05,
        );

        // Silver-sage outer stipple rings
        drawStippleBand(
          ctx,
          rng,
          cx,
          cy,
          maxDim * 0.585,
          maxDim * 0.69,
          3600,
          [
            { color: '#9ca3af', weight: 4 },
            { color: '#6b7280', weight: 4 },
            { color: '#e5e7eb', weight: 2 },
            { color: '#d9482b', weight: 1 },
          ],
          0.55,
          1.6,
          -1.0,
          1.0,
        );

        // Ambient planetary spheres
        const arcR = maxDim * 0.58;
        drawSphere(
          ctx,
          cx + Math.cos(-0.24) * arcR,
          cy + Math.sin(-0.24) * arcR,
          minDim * 0.024,
          '#e2dfd8',
          '#ffffff',
          '#5b5852',
        );
        drawSphere(
          ctx,
          cx + Math.cos(0.46) * (arcR * 0.97),
          cy + Math.sin(0.46) * (arcR * 0.97),
          minDim * 0.038,
          '#d8d5ce',
          '#f8fafc',
          '#3f434a',
        );
        drawSphere(
          ctx,
          cx + Math.cos(-0.42) * (arcR * 1.18),
          cy + Math.sin(-0.42) * (arcR * 1.18),
          minDim * 0.015,
          '#cb4529',
          '#fb923c',
          '#45130a',
        );
      } else if (variant === 'orbitalTerracotta') {
        const rng = mulberry32(108883);
        const bg = ctx.createLinearGradient(0, 0, w, h);
        bg.addColorStop(0, '#efe8dc');
        bg.addColorStop(1, '#e6dccd');
        ctx.fillStyle = bg;
        ctx.fillRect(0, 0, w, h);

        renderPaperGrain(ctx, rng, w, h, true);

        const cx = -w * 0.24;
        const cy = h * 0.5;

        // Fine taupe ink bands
        for (let i = 0; i < 20; i++) {
          const r = maxDim * (0.4 + i * 0.0055);
          ctx.strokeStyle = 'rgba(120, 74, 56, 0.26)';
          ctx.lineWidth = 0.85;
          ctx.beginPath();
          ctx.arc(cx, cy, r, -0.95, 0.95);
          ctx.stroke();
        }

        // Rich vermilion-terracotta stippled streams
        drawStippleBand(
          ctx,
          rng,
          cx,
          cy,
          maxDim * 0.52,
          maxDim * 0.82,
          7200,
          [
            { color: '#9c3627', weight: 5 },
            { color: '#be6a48', weight: 3 },
            { color: '#782218', weight: 3 },
          ],
          0.6,
          1.85,
          -0.95,
          0.95,
        );

        // Signature textured matte terracotta sphere
        drawSphere(
          ctx,
          cx + maxDim * 0.51,
          cy - minDim * 0.03,
          minDim * 0.145,
          '#9e3425',
          '#b94635',
          '#5b1810',
        );
        drawSphere(
          ctx,
          cx + maxDim * 0.68,
          cy - minDim * 0.22,
          minDim * 0.014,
          '#b53b29',
          '#e06652',
          '#661d12',
        );

        ctx.strokeStyle = 'rgba(24, 24, 27, 0.25)';
        ctx.lineWidth = 2;
        ctx.strokeRect(8, 8, w - 16, h - 16);
      } else {
        // orbitalLunar
        const rng = mulberry32(108884);
        ctx.fillStyle = '#07090d';
        ctx.fillRect(0, 0, w, h);

        renderPaperGrain(ctx, rng, w, h, false);

        const cx = -w * 0.26;
        const cy = h * 0.5;

        // Left Slate Dark Groove Disc
        ctx.save();
        ctx.fillStyle = '#111621';
        ctx.beginPath();
        ctx.arc(cx, cy, maxDim * 0.36, -1.1, 1.1);
        ctx.fill();
        for (let i = 0; i < 26; i++) {
          ctx.strokeStyle = 'rgba(148, 163, 184, 0.1)';
          ctx.lineWidth = 0.8;
          ctx.beginPath();
          ctx.arc(cx, cy, maxDim * (0.14 + i * 0.0085), -1.05, 1.05);
          ctx.stroke();
        }
        ctx.restore();

        // Twin Pewter + Ruby Stippled Space Ribbons
        drawStippleBand(
          ctx,
          rng,
          cx,
          cy,
          maxDim * 0.38,
          maxDim * 0.45,
          2800,
          [
            { color: '#94a3b8', weight: 5 },
            { color: '#64748b', weight: 3 },
            { color: '#ef4444', weight: 1 },
          ],
          0.55,
          1.6,
          -1.0,
          1.0,
        );
        drawStippleBand(
          ctx,
          rng,
          cx,
          cy,
          maxDim * 0.62,
          maxDim * 0.78,
          5600,
          [
            { color: '#cbd5e1', weight: 4 },
            { color: '#64748b', weight: 5 },
            { color: '#dc2626', weight: 1 },
          ],
          0.6,
          1.75,
          -0.95,
          0.95,
        );

        drawSphere(
          ctx,
          cx + maxDim * 0.53,
          cy + minDim * 0.04,
          minDim * 0.021,
          '#e2e8f0',
          '#ffffff',
          '#475569',
        );
        drawSphere(
          ctx,
          cx + maxDim * 0.62,
          cy + minDim * 0.045,
          minDim * 0.032,
          '#cf3a24',
          '#f87171',
          '#5b130a',
        );
        drawSphere(
          ctx,
          cx + maxDim * 0.69,
          cy + minDim * 0.25,
          minDim * 0.028,
          '#4b5563',
          '#9ca3af',
          '#111827',
        );

        ctx.strokeStyle = 'rgba(235, 229, 218, 0.38)';
        ctx.lineWidth = 4;
        ctx.strokeRect(4, 4, w - 8, h - 8);
      }

      if (orbitalBitmapCache.size >= 4) {
        const oldest = orbitalBitmapCache.keys().next().value;
        if (oldest !== undefined) orbitalBitmapCache.delete(oldest);
      }
      orbitalBitmapCache.set(cacheKey, offscreen);
      targetCtx.setTransform(1, 0, 0, 1, 0, 0);
      targetCtx.drawImage(offscreen, 0, 0);
    };

    const schedulePaint = () => {
      if (rafId !== null) cancelAnimationFrame(rafId);
      rafId = requestAnimationFrame(() => {
        rafId = null;
        paint();
      });
    };

    paint();
    const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(schedulePaint) : null;
    if (ro && canvas.parentElement) ro.observe(canvas.parentElement);
    window.addEventListener('resize', schedulePaint);
    return () => {
      if (rafId !== null) cancelAnimationFrame(rafId);
      ro?.disconnect();
      window.removeEventListener('resize', schedulePaint);
    };
  }, [variant]);

  return (
    <canvas
      ref={canvasRef}
      className="home-orbital-canvas"
      aria-hidden="true"
    />
  );
}
