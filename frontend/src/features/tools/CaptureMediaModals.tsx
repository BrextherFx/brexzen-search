import { useEffect, useRef, useState } from 'react';
import {
  Camera,
  Check,
  Copy,
  Crop,
  Download,
  Film,
  FolderOpen,
  Image as ImageIcon,
  Maximize2,
  MousePointer,
  Music,
  PenTool,
  Radio,
  RefreshCw,
  RotateCcw,
  Save,
  Scan,
  Square,
  Trash2,
  X,
} from 'lucide-react';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import { isLiveWebUrl } from '../../utils/browser';

type AnnotateTool = 'none' | 'draw' | 'rect' | 'crop';

interface StrokeOp {
  kind: 'draw' | 'rect';
  color: string;
  points?: Array<{ x: number; y: number }>;
  x?: number;
  y?: number;
  w?: number;
  h?: number;
}

export function ScreenshotModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);

  const capture = snapshot?.capturedScreenshot ?? null;
  const activeTab = snapshot?.tabs?.find((t) => t.id === snapshot.activeTabId);
  const canCapturePage = Boolean(activeTab && isLiveWebUrl(activeTab.url));

  const [tool, setTool] = useState<AnnotateTool>('none');
  const [inkColor, setInkColor] = useState('#ef4444');
  const [ops, setOps] = useState<StrokeOp[]>([]);
  const [cropRect, setCropRect] = useState<{ x: number; y: number; w: number; h: number } | null>(null);
  const [copiedTick, setCopiedTick] = useState(false);

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const baseImageRef = useRef<HTMLImageElement | null>(null);
  const dragRef = useRef<{
    active: boolean;
    tool: AnnotateTool;
    startX: number;
    startY: number;
    curX: number;
    curY: number;
    points: Array<{ x: number; y: number }>;
  } | null>(null);

  // Reset annotations when a fresh capture arrives
  useEffect(() => {
    setOps([]);
    setCropRect(null);
    setTool('none');
  }, [capture?.id, capture?.dataUrl]);

  // Paint image + vector annotations onto preview canvas
  const redrawCanvas = (
    draft?: {
      active: boolean;
      tool: AnnotateTool;
      startX: number;
      startY: number;
      curX: number;
      curY: number;
      points: Array<{ x: number; y: number }>;
    } | null,
    overrideCrop?: { x: number; y: number; w: number; h: number } | null,
  ) => {
    const canvas = canvasRef.current;
    const img = baseImageRef.current;
    if (!canvas || !img || !img.naturalWidth || !img.naturalHeight) return;

    const crop = overrideCrop !== undefined ? overrideCrop : cropRect;
    const sx = crop ? Math.max(0, Math.round(crop.x)) : 0;
    const sy = crop ? Math.max(0, Math.round(crop.y)) : 0;
    const sw = crop
      ? Math.max(8, Math.min(img.naturalWidth - sx, Math.round(crop.w)))
      : img.naturalWidth;
    const sh = crop
      ? Math.max(8, Math.min(img.naturalHeight - sy, Math.round(crop.h)))
      : img.naturalHeight;

    canvas.width = sw;
    canvas.height = sh;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    ctx.clearRect(0, 0, sw, sh);
    ctx.drawImage(img, sx, sy, sw, sh, 0, 0, sw, sh);

    const drawOp = (op: StrokeOp) => {
      ctx.strokeStyle = op.color;
      ctx.lineWidth = Math.max(3, Math.round(sw / 360));
      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';
      if (op.kind === 'draw' && op.points && op.points.length > 0) {
        ctx.beginPath();
        ctx.moveTo(op.points[0].x - sx, op.points[0].y - sy);
        for (let i = 1; i < op.points.length; i++) {
          ctx.lineTo(op.points[i].x - sx, op.points[i].y - sy);
        }
        ctx.stroke();
      } else if (op.kind === 'rect' && op.w && op.h) {
        ctx.strokeRect((op.x ?? 0) - sx, (op.y ?? 0) - sy, op.w, op.h);
      }
    };

    for (const op of ops) drawOp(op);

    if (draft?.active) {
      if (draft.tool === 'draw') {
        drawOp({ kind: 'draw', color: inkColor, points: draft.points });
      } else if (draft.tool === 'rect') {
        const rx = Math.min(draft.startX, draft.curX);
        const ry = Math.min(draft.startY, draft.curY);
        const rw = Math.abs(draft.curX - draft.startX);
        const rh = Math.abs(draft.curY - draft.startY);
        drawOp({ kind: 'rect', color: inkColor, x: rx, y: ry, w: rw, h: rh });
      } else if (draft.tool === 'crop') {
        const rx = Math.min(draft.startX, draft.curX) - sx;
        const ry = Math.min(draft.startY, draft.curY) - sy;
        const rw = Math.abs(draft.curX - draft.startX);
        const rh = Math.abs(draft.curY - draft.startY);
        ctx.save();
        ctx.fillStyle = 'rgba(0, 0, 0, 0.45)';
        ctx.fillRect(0, 0, sw, sh);
        ctx.clearRect(rx, ry, rw, rh);
        ctx.drawImage(img, sx + rx, sy + ry, rw, rh, rx, ry, rw, rh);
        ctx.strokeStyle = '#ffffff';
        ctx.lineWidth = 2;
        ctx.strokeRect(rx, ry, rw, rh);
        ctx.restore();
      }
    }
  };

  useEffect(() => {
    if (!capture?.dataUrl) {
      baseImageRef.current = null;
      return;
    }
    const img = new Image();
    img.onload = () => {
      baseImageRef.current = img;
      redrawCanvas(null);
    };
    img.src = capture.dataUrl;
  }, [capture?.dataUrl]);

  useEffect(() => {
    redrawCanvas(null);
  }, [ops, cropRect]);

  const toImageCoords = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    if (!canvas) return { x: 0, y: 0 };
    const rect = canvas.getBoundingClientRect();
    const ox = cropRect ? cropRect.x : 0;
    const oy = cropRect ? cropRect.y : 0;
    const scaleX = canvas.width / Math.max(1, rect.width);
    const scaleY = canvas.height / Math.max(1, rect.height);
    return {
      x: ox + (e.clientX - rect.left) * scaleX,
      y: oy + (e.clientY - rect.top) * scaleY,
    };
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (tool === 'none' || !baseImageRef.current) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const pt = toImageCoords(e);
    dragRef.current = {
      active: true,
      tool,
      startX: pt.x,
      startY: pt.y,
      curX: pt.x,
      curY: pt.y,
      points: [pt],
    };
    redrawCanvas(dragRef.current);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const d = dragRef.current;
    if (!d || !d.active) return;
    const pt = toImageCoords(e);
    d.curX = pt.x;
    d.curY = pt.y;
    if (d.tool === 'draw') {
      d.points.push(pt);
    }
    redrawCanvas(d);
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const d = dragRef.current;
    if (!d || !d.active) return;
    try {
      e.currentTarget.releasePointerCapture(e.pointerId);
    } catch {
      /* ignore */
    }
    dragRef.current = null;
    if (d.tool === 'draw' && d.points.length >= 2) {
      setOps((prev) => [...prev, { kind: 'draw', color: inkColor, points: d.points }]);
    } else if (d.tool === 'rect') {
      const rx = Math.min(d.startX, d.curX);
      const ry = Math.min(d.startY, d.curY);
      const rw = Math.abs(d.curX - d.startX);
      const rh = Math.abs(d.curY - d.startY);
      if (rw >= 6 && rh >= 6) {
        setOps((prev) => [...prev, { kind: 'rect', color: inkColor, x: rx, y: ry, w: rw, h: rh }]);
      } else {
        redrawCanvas(null);
      }
    } else if (d.tool === 'crop') {
      const rx = Math.min(d.startX, d.curX);
      const ry = Math.min(d.startY, d.curY);
      const rw = Math.abs(d.curX - d.startX);
      const rh = Math.abs(d.curY - d.startY);
      if (rw >= 16 && rh >= 16) {
        setCropRect({ x: rx, y: ry, w: rw, h: rh });
        setTool('none');
      } else {
        redrawCanvas(null);
      }
    }
  };

  const exportEditedDataUrl = (): string | undefined => {
    if (!canvasRef.current || (ops.length === 0 && !cropRect)) {
      return undefined;
    }
    return canvasRef.current.toDataURL('image/png');
  };

  const triggerCopyImage = () => {
    postToHost({
      type: 'copy_screenshot_clipboard',
      dataUrl: exportEditedDataUrl(),
    });
    setCopiedTick(true);
    setTimeout(() => setCopiedTick(false), 1400);
  };

  const triggerSaveAs = () => {
    postToHost({
      type: 'save_screenshot_as',
      dataUrl: exportEditedDataUrl(),
    });
  };

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div
        className="modal-card modal-card-wide allow-text-select"
        style={{ maxWidth: 820 }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-head">
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8, fontWeight: 600 }}>
            <Camera size={16} strokeWidth={1.6} style={{ color: 'var(--accent)' }} />
            Screenshot Studio
          </span>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <kbd className="topbar-kbd">Ctrl Shift X</kbd>
            <button type="button" className="icon-btn" onClick={closeAllModals}>
              <X size={15} />
            </button>
          </div>
        </div>

        <div className="modal-body" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <div className="capture-mode-strip">
            <button
              type="button"
              className="capture-mode-card"
              disabled={!canCapturePage}
              onClick={() => postToHost({ type: 'start_screenshot_capture', mode: 'visible' })}
            >
              <Scan size={16} strokeWidth={1.6} />
              <div>
                <div className="capture-mode-title">Visible Page</div>
                <div className="capture-mode-sub">Current viewport PNG</div>
              </div>
            </button>

            <button
              type="button"
              className="capture-mode-card"
              disabled={!canCapturePage}
              onClick={() => postToHost({ type: 'start_screenshot_capture', mode: 'area' })}
            >
              <MousePointer size={16} strokeWidth={1.6} />
              <div>
                <div className="capture-mode-title">Select Area</div>
                <div className="capture-mode-sub">Drag box on webpage</div>
              </div>
            </button>

            <button
              type="button"
              className="capture-mode-card"
              disabled={!canCapturePage}
              onClick={() => postToHost({ type: 'start_screenshot_capture', mode: 'fullpage' })}
            >
              <Maximize2 size={16} strokeWidth={1.6} />
              <div>
                <div className="capture-mode-title">Full Page</div>
                <div className="capture-mode-sub">Beyond viewport height</div>
              </div>
            </button>
          </div>

          {!canCapturePage && (
            <div className="capture-empty-note">
              Open any website tab first to capture Visible Page, Select Area, or Full Page screenshots.
            </div>
          )}

          {capture ? (
            <>
              <div className="capture-toolbar">
                <div className="capture-tool-group">
                  <button
                    type="button"
                    className={`btn btn-sm ${tool === 'draw' ? 'btn-primary' : ''}`}
                    onClick={() => setTool((t) => (t === 'draw' ? 'none' : 'draw'))}
                  >
                    <PenTool size={13} /> Draw
                  </button>
                  <button
                    type="button"
                    className={`btn btn-sm ${tool === 'rect' ? 'btn-primary' : ''}`}
                    onClick={() => setTool((t) => (t === 'rect' ? 'none' : 'rect'))}
                  >
                    <Square size={13} /> Box
                  </button>
                  <button
                    type="button"
                    className={`btn btn-sm ${tool === 'crop' ? 'btn-primary' : ''}`}
                    onClick={() => setTool((t) => (t === 'crop' ? 'none' : 'crop'))}
                  >
                    <Crop size={13} /> Crop
                  </button>

                  {['#ef4444', '#f59e0b', '#22c55e', '#3b82f6'].map((c) => (
                    <button
                      key={c}
                      type="button"
                      className={`capture-swatch ${inkColor === c ? 'is-selected' : ''}`}
                      style={{ background: c }}
                      title={`Ink ${c}`}
                      onClick={() => setInkColor(c)}
                    />
                  ))}

                  {(ops.length > 0 || cropRect) && (
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => {
                        setOps([]);
                        setCropRect(null);
                      }}
                    >
                      <RotateCcw size={13} /> Reset
                    </button>
                  )}
                </div>

                <div className="capture-tool-group">
                  <button type="button" className="btn btn-sm btn-primary" onClick={triggerCopyImage}>
                    {copiedTick ? <Check size={13} /> : <Copy size={13} />}
                    {copiedTick ? 'Copied' : 'Copy Image'}
                  </button>
                  <button type="button" className="btn btn-sm" onClick={triggerSaveAs}>
                    <Save size={13} /> Save PNG
                  </button>
                  {capture.savedPath && (
                    <button
                      type="button"
                      className="btn btn-sm"
                      title="Show in Explorer"
                      onClick={() =>
                        postToHost({ type: 'download_action', action: 'reveal', path: capture.savedPath })
                      }
                    >
                      <FolderOpen size={13} />
                    </button>
                  )}
                  <button
                    type="button"
                    className="btn btn-sm"
                    title="Dismiss preview"
                    onClick={() => postToHost({ type: 'clear_screenshot' })}
                  >
                    <Trash2 size={13} />
                  </button>
                </div>
              </div>

              <div className="capture-canvas-stage">
                <canvas
                  ref={canvasRef}
                  className={`capture-canvas ${tool !== 'none' ? 'is-editing' : ''}`}
                  onPointerDown={handlePointerDown}
                  onPointerMove={handlePointerMove}
                  onPointerUp={handlePointerUp}
                />
              </div>

              <div className="capture-meta-bar">
                <span>
                  {capture.tabTitle} · {capture.mode}
                </span>
                <span style={{ fontVariantNumeric: 'tabular-nums' }}>
                  {cropRect
                    ? `${Math.round(cropRect.w)} x ${Math.round(cropRect.h)} px (cropped)`
                    : baseImageRef.current
                      ? `${baseImageRef.current.naturalWidth} x ${baseImageRef.current.naturalHeight} px`
                      : capture.fileName}
                </span>
              </div>
            </>
          ) : (
            <div className="capture-empty-stage">
              <Camera size={24} strokeWidth={1.4} style={{ color: 'var(--text-muted)' }} />
              <div style={{ fontWeight: 500, color: 'var(--text-primary)' }}>
                Pick a capture mode above to snapshot the page
              </div>
              <div style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                Saved automatically to Pictures\Brexzen Search with instant clipboard copy
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

export function MediaDownloaderModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);

  const [filter, setFilter] = useState<'all' | 'video' | 'image'>('all');
  const [directUrl, setDirectUrl] = useState('');
  const [copiedUrl, setCopiedUrl] = useState<string | null>(null);

  if (!snapshot) return null;

  const rank = (k: string) => (k === 'stream' ? 0 : k === 'video' ? 1 : k === 'audio' ? 2 : 3);
  const detected = [...(snapshot.detectedMedia ?? [])].sort((a, b) => rank(a.kind) - rank(b.kind));
  const activeTab = snapshot.tabs.find((t) => t.id === snapshot.activeTabId);
  const canScan = Boolean(activeTab && isLiveWebUrl(activeTab.url));

  const filtered = detected.filter((item) => {
    if (filter === 'all') return true;
    if (filter === 'video') return item.kind !== 'image';
    return item.kind === 'image';
  });

  const activeDownloads = snapshot.downloads.filter((d) =>
    d.state === 'downloading' || d.state === 'resuming' || d.state === 'pausing' || d.state === 'paused',
  );

  const iconFor = (kind: string) => {
    if (kind === 'audio') return <Music size={14} />;
    if (kind === 'stream') return <Radio size={14} />;
    if (kind === 'image') return <ImageIcon size={14} />;
    return <Film size={14} />;
  };

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div
        className="modal-card modal-card-wide allow-text-select"
        style={{ maxWidth: 680 }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-head">
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8, fontWeight: 600 }}>
            <Download size={16} strokeWidth={1.6} style={{ color: 'var(--accent)' }} />
            Media Downloader
          </span>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <button
              type="button"
              className="btn btn-sm"
              disabled={!canScan}
              onClick={() => postToHost({ type: 'scan_page_media' })}
            >
              <RefreshCw size={13} /> Scan Page
            </button>
            <button type="button" className="icon-btn" onClick={closeAllModals}>
              <X size={15} />
            </button>
          </div>
        </div>

        <div className="modal-body" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
          <form
            className="media-direct-row"
            onSubmit={(e) => {
              e.preventDefault();
              if (!directUrl.trim()) return;
              postToHost({ type: 'download_media_url', url: directUrl.trim() });
              setDirectUrl('');
            }}
          >
            <input
              type="url"
              className="field-input allow-text-select"
              style={{ flex: 1 }}
              placeholder="Paste direct video, audio, or image URL (https://...)"
              value={directUrl}
              onChange={(e) => setDirectUrl(e.target.value)}
            />
            <button type="submit" className="btn btn-primary" disabled={!directUrl.trim()}>
              <Download size={14} /> Download
            </button>
          </form>

          <div className="media-filter-tabs">
            {[
              { id: 'all', label: `All (${detected.length})` },
              {
                id: 'video',
                label: `Video & Audio (${detected.filter((d) => d.kind !== 'image').length})`,
              },
              {
                id: 'image',
                label: `Images (${detected.filter((d) => d.kind === 'image').length})`,
              },
            ].map((tab) => (
              <button
                key={tab.id}
                type="button"
                className={`media-filter-tab ${filter === tab.id ? 'is-active' : ''}`}
                onClick={() => setFilter(tab.id as typeof filter)}
              >
                {tab.label}
              </button>
            ))}
          </div>

          <div className="media-list-scroll">
            {filtered.length === 0 ? (
              <div className="capture-empty-stage" style={{ minHeight: 160 }}>
                <Film size={22} strokeWidth={1.4} style={{ color: 'var(--text-muted)' }} />
                <div style={{ fontWeight: 500, color: 'var(--text-primary)' }}>
                  No direct media detected on this page yet
                </div>
                <div style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                  Play a video or audio clip, click Scan Page, or paste any direct media URL above
                </div>
              </div>
            ) : (
              filtered.map((item) => (
                <div key={item.url} className="media-item-row">
                  <div className="media-item-icon">{iconFor(item.kind)}</div>
                  <div className="media-item-info">
                    <div className="media-item-title">{item.title || item.url}</div>
                    <div className="media-item-meta">
                      <span className="media-badge">{item.ext || item.kind}</span>
                      {item.resolution && <span className="media-badge">{item.resolution}</span>}
                      <span className="media-url-preview">{item.url}</span>
                    </div>
                  </div>
                  <div className="media-item-actions">
                    <button
                      type="button"
                      className="btn btn-sm"
                      title="Copy link"
                      onClick={() => {
                        postToHost({ type: 'copy_address_text', text: item.url, clean: false });
                        setCopiedUrl(item.url);
                        setTimeout(() => setCopiedUrl(null), 1400);
                      }}
                    >
                      {copiedUrl === item.url ? <Check size={13} /> : <Copy size={13} />}
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm btn-primary"
                      onClick={() =>
                        postToHost({
                          type: 'download_media_url',
                          url: item.url,
                          title: item.title,
                        })
                      }
                    >
                      <Download size={13} /> Save
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>

          {activeDownloads.length > 0 && (
            <div className="media-active-downloads">
              <div style={{ fontSize: 12, fontWeight: 600, color: 'var(--text-secondary)' }}>
                Active Transfers ({activeDownloads.length})
              </div>
              {activeDownloads.slice(0, 3).map((d) => {
                const pct = d.totalBytes > 0 ? Math.min(100, Math.round((d.completedBytes / d.totalBytes) * 100)) : 0;
                return (
                  <div key={d.id} className="media-transfer-row">
                    <div style={{ minWidth: 0, flex: 1 }}>
                      <div className="media-item-title" style={{ fontSize: 12 }}>
                        {d.fileName}
                      </div>
                      <div className="media-progress-track">
                        <div className="media-progress-fill" style={{ width: `${pct}%` }} />
                      </div>
                    </div>
                    <span style={{ fontSize: 11, fontVariantNumeric: 'tabular-nums', color: 'var(--text-muted)' }}>
                      {pct > 0 ? `${pct}%` : `${Math.round(d.completedBytes / 1024)} KB`}
                    </span>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => postToHost({ type: 'download_action', action: 'cancel', id: d.id })}
                    >
                      Cancel
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
