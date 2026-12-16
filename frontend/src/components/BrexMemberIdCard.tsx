import { useMemo, useRef, useState } from 'react';
import { Check, Download, RefreshCw, Share2 } from 'lucide-react';

export interface BrexMemberIdCardProps {
  firstName: string;
  age: string;
  role: string;
  spaceName?: string;
  spaceHex?: string;
  memberIdNumber?: string;
  preview?: boolean;
  compact?: boolean;
  shieldEnabled?: boolean;
  aiEnabled?: boolean;
}

type CardVariant = 'editorial' | 'obsidian' | 'cobalt';

interface EditorialPalette {
  paper: string;
  ink: string;
  inkMuted: string;
  artGradA: string;
  artGradB: string;
  artArc: string;
  artMoon: string;
  artPlanet: string;
  border: string;
}

const PALETTES: Record<CardVariant, EditorialPalette> = {
  editorial: {
    paper: '#FFFBE8',
    ink: '#DF3B24',
    inkMuted: 'rgba(223, 59, 36, 0.72)',
    artGradA: '#F6BE9E',
    artGradB: '#EB785C',
    artArc: '#FBDAC9',
    artMoon: '#FFF6E6',
    artPlanet: '#E86344',
    border: 'rgba(223, 59, 36, 0.22)',
  },
  obsidian: {
    paper: '#0C0C0F',
    ink: '#FAFAFA',
    inkMuted: 'rgba(250, 250, 250, 0.68)',
    artGradA: '#27272A',
    artGradB: '#18181B',
    artArc: '#3F3F46',
    artMoon: '#F4F4F5',
    artPlanet: '#F43F5E',
    border: 'rgba(255, 255, 255, 0.16)',
  },
  cobalt: {
    paper: '#F7F8FC',
    ink: '#1D4ED8',
    inkMuted: 'rgba(29, 78, 216, 0.72)',
    artGradA: '#BFDBFE',
    artGradB: '#3B82F6',
    artArc: '#DBEAFE',
    artMoon: '#F8FAFC',
    artPlanet: '#2563EB',
    border: 'rgba(29, 78, 216, 0.22)',
  },
};

function deriveThreeLetterCode(name: string): string {
  const letters = name.replace(/[^a-zA-Z]/g, '').toUpperCase();
  if (letters.length === 0) return 'BRX';
  if (letters.length <= 3) return letters.padEnd(3, 'X');
  const first = letters[0];
  const mid = letters[Math.floor(letters.length / 2)];
  const last = letters[letters.length - 1];
  return `${first}${mid}${last}`;
}

function formatMintedDate(): string {
  const d = new Date();
  const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  return `${months[d.getMonth()]} ${String(d.getDate()).padStart(2, '0')}, ${d.getFullYear()}`;
}

function drawRoundedRectPath(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.lineTo(x + w - r, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + r);
  ctx.lineTo(x + w, y + h - r);
  ctx.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
  ctx.lineTo(x + r, y + h);
  ctx.quadraticCurveTo(x, y + h, x, y + h - r);
  ctx.lineTo(x, y + r);
  ctx.quadraticCurveTo(x, y, x + r, y);
  ctx.closePath();
}

/**
 * Renders the exact same editorial poster Member ID Card to a crisp 1080x1600 PNG canvas
 * so exported/shared cards match the live 3D card pixel-for-pixel.
 */
export function renderEditorialIdCardPng(opts: {
  name: string;
  subtitle: string;
  code: string;
  dateStr: string;
  variant: CardVariant;
  spaceHex?: string;
}): HTMLCanvasElement {
  const W = 1080;
  const H = 1600;
  const canvas = document.createElement('canvas');
  canvas.width = W;
  canvas.height = H;
  const ctx = canvas.getContext('2d')!;
  const pal = PALETTES[opts.variant];

  // Outer warm matte card stock
  ctx.save();
  drawRoundedRectPath(ctx, 0, 0, W, H, 56);
  ctx.clip();
  ctx.fillStyle = pal.paper;
  ctx.fillRect(0, 0, W, H);

  // Top geometric orbital artwork window (matches reference image proportions)
  const pad = 72;
  const artX = pad;
  const artY = pad;
  const artW = W - pad * 2;
  const artH = Math.round(artW * 0.94);

  ctx.save();
  drawRoundedRectPath(ctx, artX, artY, artW, artH, 20);
  ctx.clip();

  const grad = ctx.createLinearGradient(artX, artY, artX + artW, artY + artH);
  grad.addColorStop(0, pal.artGradA);
  grad.addColorStop(1, pal.artGradB);
  ctx.fillStyle = grad;
  ctx.fillRect(artX, artY, artW, artH);

  // Sweeping outer crescent circle
  ctx.fillStyle = pal.artArc;
  ctx.beginPath();
  ctx.arc(artX + artW * 0.71, artY + artH * 0.70, artW * 0.605, 0, Math.PI * 2);
  ctx.fill();

  // Upper soft cream oval moon
  ctx.save();
  ctx.translate(artX + artW * 0.55, artY + artH * 0.225);
  ctx.rotate((-26 * Math.PI) / 180);
  ctx.fillStyle = pal.artMoon;
  ctx.beginPath();
  ctx.ellipse(0, 0, artW * 0.165, artW * 0.132, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();

  // Lower-left soft cream vertical oval moon
  ctx.save();
  ctx.translate(artX + artW * 0.24, artY + artH * 0.655);
  ctx.rotate((5 * Math.PI) / 180);
  ctx.fillStyle = pal.artMoon;
  ctx.beginPath();
  ctx.ellipse(0, 0, artW * 0.128, artW * 0.172, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();

  // Bold foreground coral planet circle
  ctx.fillStyle = opts.variant === 'obsidian' && opts.spaceHex ? opts.spaceHex : pal.artPlanet;
  ctx.beginPath();
  ctx.arc(artX + artW * 0.70, artY + artH * 0.685, artW * 0.375, 0, Math.PI * 2);
  ctx.fill();

  ctx.restore();

  // Bold Display Member Name
  ctx.fillStyle = pal.ink;
  ctx.textBaseline = 'alphabetic';
  let nameSize = 114;
  ctx.font = `900 ${nameSize}px "Inter", "Segoe UI", system-ui, sans-serif`;
  while (ctx.measureText(opts.name).width > artW && nameSize > 62) {
    nameSize -= 6;
    ctx.font = `900 ${nameSize}px "Inter", "Segoe UI", system-ui, sans-serif`;
  }
  const nameY = artY + artH + 148;
  ctx.fillText(opts.name, pad, nameY);

  // Monospace Role Epithet Subtitle
  ctx.font = `600 44px ui-monospace, "Cascadia Mono", Consolas, monospace`;
  ctx.fillText(opts.subtitle, pad, nameY + 66);

  // Tilted Circular Rubber Stamp Seal ("EARLY '26")
  const stampR = 92;
  const stampCx = pad + stampR + 4;
  const stampCy = nameY + 190;
  ctx.save();
  ctx.translate(stampCx, stampCy);
  ctx.rotate((-11 * Math.PI) / 180);

  ctx.strokeStyle = pal.ink;
  ctx.lineWidth = 6.5;
  ctx.beginPath();
  ctx.arc(0, 0, stampR, 0, Math.PI * 2);
  ctx.stroke();

  ctx.lineWidth = 4;
  ctx.setLineDash([10, 8]);
  ctx.beginPath();
  ctx.arc(0, 0, stampR - 14, 0, Math.PI * 2);
  ctx.stroke();
  ctx.setLineDash([]);

  ctx.fillStyle = pal.ink;
  ctx.textAlign = 'center';
  ctx.font = `800 26px "Inter", "Segoe UI", system-ui, sans-serif`;
  ctx.fillText('EARLY', 0, -18);
  ctx.font = `900 62px "Inter", "Segoe UI", system-ui, sans-serif`;
  ctx.fillText("'26", 0, 44);
  ctx.restore();

  // Bottom-Left 3-Part Passport Ticket Pill ([CODE | //// | DATE])
  const footerBottom = H - pad;
  const pillH = 74;
  const pillY = footerBottom - pillH;
  const codeW = 148;
  const hatchW = 54;
  ctx.font = `700 32px "Inter", "Segoe UI", system-ui, sans-serif`;
  const dateW = Math.max(255, Math.ceil(ctx.measureText(opts.dateStr).width) + 56);
  const pillW = codeW + hatchW + dateW;

  ctx.save();
  drawRoundedRectPath(ctx, pad, pillY, pillW, pillH, 18);
  ctx.clip();

  // Hatched diagonal stripe middle compartment
  const hx = pad + codeW;
  ctx.strokeStyle = pal.ink;
  ctx.lineWidth = 3.2;
  ctx.beginPath();
  for (let offset = -pillH; offset < hatchW + pillH; offset += 12) {
    ctx.moveTo(hx + offset, pillY + pillH);
    ctx.lineTo(hx + offset + pillH, pillY);
  }
  ctx.stroke();

  // Compartment dividers
  ctx.fillStyle = pal.paper;
  ctx.fillRect(pad, pillY, codeW, pillH);
  ctx.fillRect(hx + hatchW, pillY, dateW, pillH);

  ctx.strokeStyle = pal.ink;
  ctx.lineWidth = 4;
  ctx.beginPath();
  ctx.moveTo(hx, pillY);
  ctx.lineTo(hx, pillY + pillH);
  ctx.moveTo(hx + hatchW, pillY);
  ctx.lineTo(hx + hatchW, pillY + pillH);
  ctx.stroke();
  ctx.restore();

  // Pill outer border
  ctx.strokeStyle = pal.ink;
  ctx.lineWidth = 4.5;
  drawRoundedRectPath(ctx, pad, pillY, pillW, pillH, 18);
  ctx.stroke();

  // Ticket text
  ctx.fillStyle = pal.ink;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.font = `800 32px "Inter", "Segoe UI", system-ui, sans-serif`;
  ctx.fillText(opts.code, pad + codeW / 2, pillY + pillH / 2 + 2);
  ctx.font = `700 32px "Inter", "Segoe UI", system-ui, sans-serif`;
  ctx.fillText(opts.dateStr, hx + hatchW + dateW / 2, pillY + pillH / 2 + 2);

  // Bottom-Right Editorial Serif Mark ("OPEN / SOURCE")
  ctx.textAlign = 'right';
  ctx.textBaseline = 'alphabetic';
  ctx.font = `600 44px Georgia, "Times New Roman", serif`;
  ctx.fillText('OPEN', W - pad, footerBottom - 54);
  ctx.fillText('SOURCE', W - pad, footerBottom - 4);

  // Subtle card border hairline
  ctx.strokeStyle = pal.border;
  ctx.lineWidth = 4;
  drawRoundedRectPath(ctx, 2, 2, W - 4, H - 4, 54);
  ctx.stroke();
  ctx.restore();

  return canvas;
}

export function BrexMemberIdCard({
  firstName,
  age,
  role,
  spaceName = 'Personal',
  spaceHex = '#6366f1',
  memberIdNumber = '020040',
  preview = false,
  compact = false,
  shieldEnabled = true,
  aiEnabled = true,
}: BrexMemberIdCardProps) {
  const wrapRef = useRef<HTMLDivElement>(null);
  const [flipped, setFlipped] = useState(false);
  const [variant, setVariant] = useState<CardVariant>('editorial');
  const [shareState, setShareState] = useState<'idle' | 'copied' | 'saved'>('idle');
  const [tilt, setTilt] = useState({ rx: 0, ry: 0, gx: -100, ga: 0 });

  const cleanName = firstName.trim() || 'Explorer';
  const cleanAge = age.trim() ? `${age.trim()} yrs` : '—';
  const cleanRole = role.trim() || 'Tabkeeper';
  const subtitle = age.trim() ? `${cleanRole} · ${cleanAge}` : `Zesty ${cleanRole}`;
  const handle =
    cleanName
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '')
      .slice(0, 14) || 'explorer';
  const code = deriveThreeLetterCode(cleanName);
  const mintedDate = useMemo(() => formatMintedDate(), []);
  const serial = `BS-${(memberIdNumber || '020040').padStart(6, '0')}`;
  const pal = PALETTES[variant];

  const handleMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const el = wrapRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    const px = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    const py = Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height));
    const nx = (px - 0.5) * 2;
    const ny = (py - 0.5) * 2;
    setTilt({
      rx: Number((-ny * 11).toFixed(2)),
      ry: Number((nx * 13).toFixed(2)),
      gx: Number((-100 + px * 200).toFixed(1)),
      ga: 0.48,
    });
  };

  const resetTilt = () => {
    setTilt({ rx: 0, ry: 0, gx: -100, ga: 0 });
  };

  const handleShareOrExport = async (mode: 'share' | 'download') => {
    const canvas = renderEditorialIdCardPng({
      name: cleanName,
      subtitle,
      code,
      dateStr: mintedDate,
      variant,
      spaceHex,
    });

    const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'));
    if (!blob) return;

    const fileName = `Brexzen-Search-ID-${handle}.png`;
    if (mode === 'share') {
      // Try copying crisp PNG directly to clipboard first, plus trigger Web Share if supported
      try {
        if (navigator.clipboard && 'ClipboardItem' in window) {
          await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
          setShareState('copied');
          setTimeout(() => setShareState('idle'), 2200);
          return;
        }
      } catch {
        // Fallback to download below
      }
    }

    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = fileName;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1500);
    setShareState('saved');
    setTimeout(() => setShareState('idle'), 2200);
  };

  const cardStyle = {
    transform: `rotateX(${tilt.rx}deg) rotateY(${flipped ? 180 + tilt.ry : tilt.ry}deg)`,
    '--idc-glare-x': `${tilt.gx}%`,
    '--idc-glare-a': String(tilt.ga),
    '--idc-paper': pal.paper,
    '--idc-ink': pal.ink,
    '--idc-ink-muted': pal.inkMuted,
    '--idc-border': pal.border,
    '--space-accent': spaceHex,
  } as React.CSSProperties;

  const planetFill = variant === 'obsidian' && spaceHex ? spaceHex : pal.artPlanet;

  return (
    <div className={`idc-stage ${compact ? 'is-compact' : ''}`} data-card-design="editorial-poster">
      <div
        ref={wrapRef}
        className={`idc-wrap idc-theme-${variant}`}
        onPointerMove={handleMove}
        onPointerLeave={resetTilt}
      >
        <div
          className={`idc-card ${flipped ? 'is-flipped' : ''}`}
          role="button"
          tabIndex={0}
          aria-pressed={flipped}
          aria-label={
            flipped
              ? 'Brexzen Search ID Card back side. Click to flip.'
              : 'Brexzen Search ID Card front side. Click to flip.'
          }
          style={cardStyle}
          onClick={() => setFlipped((f) => !f)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' || e.key === ' ') {
              e.preventDefault();
              setFlipped((f) => !f);
            }
          }}
        >
          {/* FRONT FACE — Editorial Poster Passport Member Card */}
          <div className="idc-face idc-face-front">
            <div className="idc-face-clip idc-editorial-clip">
              {/* Top Square Geometric Orbital Artwork Window */}
              <div className="idc-ed-art">
                <svg
                  className="idc-ed-art-svg"
                  viewBox="0 0 360 338"
                  preserveAspectRatio="xMidYMid slice"
                  aria-hidden="true"
                >
                  <defs>
                    <linearGradient id={`ed-bg-${variant}-${serial}`} x1="0%" y1="0%" x2="100%" y2="100%">
                      <stop offset="0%" stopColor={pal.artGradA} />
                      <stop offset="100%" stopColor={pal.artGradB} />
                    </linearGradient>
                  </defs>
                  <rect width="360" height="338" fill={`url(#ed-bg-${variant}-${serial})`} />
                  <circle cx="256" cy="236" r="218" fill={pal.artArc} />
                  <ellipse
                    cx="198"
                    cy="76"
                    rx="59"
                    ry="47"
                    transform="rotate(-26 198 76)"
                    fill={pal.artMoon}
                  />
                  <ellipse
                    cx="86"
                    cy="222"
                    rx="46"
                    ry="61"
                    transform="rotate(5 86 222)"
                    fill={pal.artMoon}
                  />
                  <circle cx="252" cy="232" r="135" fill={planetFill} />
                </svg>
              </div>

              {/* Bold Editorial Typography + Circular Stamp */}
              <div className="idc-front-text idc-ed-body">
                <h3 className="idc-ed-name">{cleanName}</h3>
                <div className="idc-ed-role">{subtitle}</div>

                <div className="idc-ed-stamp" aria-hidden="true">
                  <div className="idc-ed-stamp-inner">
                    <span className="idc-ed-stamp-top">EARLY</span>
                    <span className="idc-ed-stamp-yr">&apos;26</span>
                  </div>
                </div>
              </div>

              {/* Bottom Ticket Pill + Open Source Mark */}
              <div className="idc-ed-footer">
                <div className="idc-ed-ticket" title={`Space: ${spaceName} · ${serial}`}>
                  <span className="idc-ed-code">{code}</span>
                  <span className="idc-ed-hatch" aria-hidden="true" />
                  <span className="idc-ed-date">{mintedDate}</span>
                </div>
                <div className="idc-ed-brand">
                  <span>OPEN</span>
                  <span>SOURCE</span>
                </div>
              </div>

              {/* Subtle Aceternity Paper Sheen Glare */}
              <div className="idc-glare-wrap" aria-hidden="true">
                <div className="idc-glare" />
              </div>
              <div className="idc-edge" aria-hidden="true" />
            </div>
          </div>

          {/* BACK FACE — Matching Editorial Passport Details */}
          <div className="idc-face idc-face-back">
            <div className="idc-face-clip idc-editorial-clip idc-ed-back">
              <div className="idc-ed-back-top">
                <span className="idc-ed-pass-pill">MEMBER PASS</span>
                <span className="idc-ed-serial">#{memberIdNumber || '020040'}</span>
              </div>

              <div className="idc-ed-handle-block">
                <span className="idc-handle">@{handle}</span>
                <div className="idc-ed-stripe-band" aria-hidden="true" />
              </div>

              <dl className="idc-ed-table">
                <div className="idc-ed-row">
                  <dt>Name</dt>
                  <dd>{cleanName}</dd>
                </div>
                <div className="idc-ed-row">
                  <dt>Role</dt>
                  <dd>{cleanRole}</dd>
                </div>
                <div className="idc-ed-row">
                  <dt>Age</dt>
                  <dd>{cleanAge}</dd>
                </div>
                <div className="idc-ed-row">
                  <dt>Space</dt>
                  <dd style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
                    <span className="idc-space-dot" style={{ background: spaceHex || '#DF3B24' }} />
                    {spaceName}
                  </dd>
                </div>
                <div className="idc-ed-row">
                  <dt>Shield</dt>
                  <dd>{shieldEnabled ? 'ACTIVE' : 'PAUSED'}</dd>
                </div>
                <div className="idc-ed-row">
                  <dt>AI Sidecar</dt>
                  <dd>{aiEnabled ? 'READY' : 'OFF'}</dd>
                </div>
              </dl>

              <div className="idc-ed-back-foot">
                <div className="idc-barcode" aria-hidden="true">
                  {[3, 1, 2, 1, 3, 2, 1, 1, 2, 3, 1, 2, 1, 2, 1, 3, 2, 1].map((w, i) => (
                    <span key={i} style={{ width: w * 1.5 }} />
                  ))}
                </div>
                <div className="idc-ed-back-meta">
                  <span>{preview ? 'DRAFT · V1.0.50' : 'BREXZEN v1.0.50'}</span>
                  <span>{serial}</span>
                </div>
              </div>

              <div className="idc-glare-wrap" aria-hidden="true">
                <div className="idc-glare" />
              </div>
              <div className="idc-edge" aria-hidden="true" />
            </div>
          </div>
        </div>
      </div>

      <div className="idc-controls">
        <div className="idc-actions-row">
          <button
            type="button"
            className="btn btn-sm idc-flip-btn"
            onClick={() => setFlipped((f) => !f)}
          >
            <RefreshCw size={12} strokeWidth={1.6} /> Flip ID
          </button>
          <button
            type="button"
            className="btn btn-sm idc-share-btn"
            title="Copy member pass PNG to clipboard"
            onClick={() => void handleShareOrExport('share')}
          >
            {shareState === 'copied' ? (
              <>
                <Check size={12} strokeWidth={1.6} /> Copied
              </>
            ) : (
              <>
                <Share2 size={12} strokeWidth={1.6} /> Share
              </>
            )}
          </button>
          <button
            type="button"
            className="btn btn-sm idc-download-btn"
            title="Download 1080×1600 member pass PNG"
            onClick={() => void handleShareOrExport('download')}
          >
            {shareState === 'saved' ? (
              <>
                <Check size={12} strokeWidth={1.6} /> Saved
              </>
            ) : (
              <>
                <Download size={12} strokeWidth={1.6} /> PNG
              </>
            )}
          </button>
        </div>
        <div className="idc-finish-pills" role="group" aria-label="ID Card Finish">
          <button
            type="button"
            className={`idc-finish-pill ${variant === 'editorial' ? 'is-active' : ''}`}
            onClick={() => setVariant('editorial')}
          >
            Editorial
          </button>
          <button
            type="button"
            className={`idc-finish-pill ${variant === 'obsidian' ? 'is-active' : ''}`}
            onClick={() => setVariant('obsidian')}
          >
            Obsidian
          </button>
          <button
            type="button"
            className={`idc-finish-pill ${variant === 'cobalt' ? 'is-active' : ''}`}
            onClick={() => setVariant('cobalt')}
          >
            Cobalt
          </button>
        </div>
      </div>
    </div>
  );
}
