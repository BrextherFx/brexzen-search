import { useRef } from 'react';
import { Code2, ExternalLink, X } from 'lucide-react';
import { postToHost } from '../../services/ipc';

interface DevToolsDockPanelProps {
  tabId: string;
}

/**
 * Dia-style docked Developer Tools pane rendered beside the webpage stage.
 * Uses PointerCapture on the vertical splitter so dragging over child Chromium HWNDs never drops.
 */
export function DevToolsDockPanel({ tabId }: DevToolsDockPanelProps) {
  const panelRef = useRef<HTMLElement | null>(null);
  const draggingRef = useRef(false);

  const clampWidth = (raw: number) => {
    const parentW = panelRef.current?.parentElement?.getBoundingClientRect().width || window.innerWidth;
    const minStage = 260;
    const maxW = Math.max(300, Math.min(880, parentW - minStage));
    return Math.round(Math.max(260, Math.min(maxW, raw)));
  };

  const computeDraggedWidth = (clientX: number) => {
    const rightEdge = panelRef.current?.getBoundingClientRect().right ?? window.innerWidth - 8;
    return clampWidth(rightEdge - clientX);
  };

  const finishResize = (el: HTMLDivElement, pointerId: number, clientX: number) => {
    if (!draggingRef.current) return;
    draggingRef.current = false;
    document.documentElement.classList.remove('is-resizing');
    try {
      if (el.hasPointerCapture?.(pointerId)) {
        el.releasePointerCapture(pointerId);
      }
    } catch {
      // Ignore if pointer already detached
    }
    const w = computeDraggedWidth(clientX);
    document.documentElement.style.setProperty('--devtools-w', `${w}px`);
    window.dispatchEvent(new Event('brex:layout-dirty'));
    postToHost({ type: 'update_settings', patch: { devtoolsWidth: w } });
  };

  return (
    <section ref={panelRef} className="devtools-panel" aria-label="Developer Tools">
      <div
        className="devtools-panel-resizer"
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize Developer Tools"
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          e.preventDefault();
          draggingRef.current = true;
          document.documentElement.classList.add('is-resizing');
          try {
            e.currentTarget.setPointerCapture(e.pointerId);
          } catch {
            // Best-effort pointer capture
          }
        }}
        onPointerMove={(e) => {
          if (!draggingRef.current) return;
          const w = computeDraggedWidth(e.clientX);
          document.documentElement.style.setProperty('--devtools-w', `${w}px`);
          window.dispatchEvent(new Event('brex:layout-dirty'));
        }}
        onPointerUp={(e) => finishResize(e.currentTarget, e.pointerId, e.clientX)}
        onPointerCancel={(e) => finishResize(e.currentTarget, e.pointerId, e.clientX)}
      />

      <div className="devtools-panel-header">
        <div className="devtools-panel-title">
          <Code2 size={13} />
          <span>Developer Tools</span>
        </div>
        <div className="devtools-panel-actions">
          <button
            type="button"
            className="devtools-panel-btn"
            title="Pop out DevTools into a window"
            onClick={() => postToHost({ type: 'set_devtools_docked', docked: false, tabId })}
          >
            <ExternalLink size={12} />
            <span>Pop out</span>
          </button>
          <button
            type="button"
            className="icon-btn"
            style={{ width: 22, height: 22 }}
            title="Close Developer Tools (F12)"
            aria-label="Close Developer Tools"
            onClick={() => postToHost({ type: 'close_devtools', tabId })}
          >
            <X size={13} />
          </button>
        </div>
      </div>

      <div className="devtools-host-slot" data-devtools-pane={tabId} />
    </section>
  );
}
