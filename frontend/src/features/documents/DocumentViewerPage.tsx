import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { DragEvent, ReactNode } from 'react';
import {
  AlertTriangle,
  BookOpen,
  Calculator,
  Copy,
  Download,
  ExternalLink,
  FileCode2,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  Play,
  Presentation,
  Search,
  Sparkles,
  Table2,
  Upload,
  WrapText,
  X,
} from 'lucide-react';
import { UiBadge, UiButton, UiSearchInput } from '../../components/ui';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import type { DocumentBlock, DocumentCategory, ParsedDocument } from '../../types/documents';
import { extractDocumentPath, formatBytes } from '../../utils/browser';

interface DocumentViewerPageProps {
  url: string;
  tabId?: string;
  compact?: boolean;
}

type ReadingTheme = 'auto' | 'paper' | 'sepia' | 'night';

const MAX_UPLOAD_BYTES = 48 * 1024 * 1024;

function excelColumnLabel(idx: number): string {
  let n = idx;
  let out = '';
  do {
    out = String.fromCharCode(65 + (n % 26)) + out;
    n = Math.floor(n / 26) - 1;
  } while (n >= 0);
  return out;
}

function arrayBufferToBase64(buf: ArrayBuffer): string {
  const bytes = new Uint8Array(buf);
  const chunk = 0x8000;
  let binary = '';
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

function categoryIcon(cat: DocumentCategory) {
  switch (cat) {
    case 'spreadsheet':
      return <FileSpreadsheet size={16} />;
    case 'presentation':
      return <Presentation size={16} />;
    case 'ebook':
    case 'pdf':
      return <BookOpen size={16} />;
    case 'codeOrData':
      return <FileCode2 size={16} />;
    default:
      return <FileText size={16} />;
  }
}

function highlightQuery(text: string, query: string): ReactNode {
  const q = query.trim();
  if (!q) return text;
  const lower = text.toLowerCase();
  const qLow = q.toLowerCase();
  const parts: ReactNode[] = [];
  let cursor = 0;
  let guard = 0;
  while (cursor < text.length && guard < 80) {
    const idx = lower.indexOf(qLow, cursor);
    if (idx < 0) {
      parts.push(text.slice(cursor));
      break;
    }
    if (idx > cursor) parts.push(text.slice(cursor, idx));
    parts.push(
      <mark key={`${idx}-${guard}`} className="doc-mark">
        {text.slice(idx, idx + q.length)}
      </mark>,
    );
    cursor = idx + q.length;
    guard++;
  }
  return parts.length ? parts : text;
}

function highlightMarkdownHtml(html: string, query: string): string {
  const q = query.trim();
  if (!q || typeof DOMParser === 'undefined') return html;
  try {
    const parsed = new DOMParser().parseFromString(html, 'text/html');
    const qLow = q.toLowerCase();
    const walker = parsed.createTreeWalker(parsed.body, NodeFilter.SHOW_TEXT);
    const hits: Text[] = [];
    let cur = walker.nextNode();
    while (cur) {
      const parentTag = cur.parentElement?.tagName;
      if (
        cur.nodeType === Node.TEXT_NODE &&
        parentTag !== 'SCRIPT' &&
        parentTag !== 'STYLE' &&
        (cur.nodeValue || '').toLowerCase().includes(qLow)
      ) {
        hits.push(cur as Text);
      }
      cur = walker.nextNode();
    }
    for (const node of hits) {
      const text = node.nodeValue || '';
      const low = text.toLowerCase();
      const frag = parsed.createDocumentFragment();
      let cursor = 0;
      let guard = 0;
      while (cursor < text.length && guard < 80) {
        const idx = low.indexOf(qLow, cursor);
        if (idx < 0) {
          frag.appendChild(parsed.createTextNode(text.slice(cursor)));
          break;
        }
        if (idx > cursor) frag.appendChild(parsed.createTextNode(text.slice(cursor, idx)));
        const mark = parsed.createElement('mark');
        mark.className = 'doc-mark';
        mark.textContent = text.slice(idx, idx + q.length);
        frag.appendChild(mark);
        cursor = idx + q.length;
        guard++;
      }
      node.parentNode?.replaceChild(frag, node);
    }
    return parsed.body.innerHTML;
  } catch {
    return html;
  }
}

export function DocumentViewerPage({ url, tabId, compact = false }: DocumentViewerPageProps) {
  const docPath = useMemo(() => extractDocumentPath(url), [url]);
  const docEntry = useBrowserStore((s) => (docPath ? s.documentsByPath[docPath] : undefined));
  const excelFunctions = useBrowserStore((s) => s.excelFunctions);
  const lastExcelEval = useBrowserStore((s) => s.lastExcelEval);
  const requestDocumentLoad = useBrowserStore((s) => s.requestDocumentLoad);
  const evalExcelFormula = useBrowserStore((s) => s.evalExcelFormula);

  const [query, setQuery] = useState('');
  const [theme, setTheme] = useState<ReadingTheme>('auto');
  const [fontScale, setFontScale] = useState(1);
  const [activeSheetIdx, setActiveSheetIdx] = useState(0);
  const [firstRowAsHeader, setFirstRowAsHeader] = useState(true);
  const [selectedCell, setSelectedCell] = useState<{
    r: number;
    c: number;
    val: string;
    formula?: string;
  } | null>(null);
  const [formulaDraft, setFormulaDraft] = useState('');
  const [showFormulas, setShowFormulas] = useState(false);
  const [fxDrawerOpen, setFxDrawerOpen] = useState(false);
  const [fxSearch, setFxSearch] = useState('');
  const [fxCategory, setFxCategory] = useState('All');
  const [sortCol, setSortCol] = useState<{ idx: number; asc: boolean } | null>(null);
  const [wrapCode, setWrapCode] = useState(true);
  const [copied, setCopied] = useState(false);
  const [dragActive, setDragActive] = useState(false);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    setActiveSheetIdx(0);
    setSelectedCell(null);
    setFormulaDraft('');
    setShowFormulas(false);
    setSortCol(null);
    setQuery('');
  }, [docPath]);

  useEffect(() => {
    if (!docPath) return;
    if (!docEntry || docEntry.status === 'error') {
      requestDocumentLoad(docPath, tabId);
    }
  }, [docPath, tabId, docEntry?.status, requestDocumentLoad]);

  const handleOpenBrowserFile = useCallback(async (file: File) => {
    const diskPath = (file as File & { path?: string }).path;
    if (diskPath && diskPath.trim()) {
      postToHost({ type: 'open_document_file', path: diskPath, newTab: !docPath });
      return;
    }
    if (file.size > MAX_UPLOAD_BYTES) {
      return;
    }
    const buf = await file.arrayBuffer();
    const base64 = arrayBufferToBase64(buf);
    postToHost({
      type: 'open_document_file',
      name: file.name,
      base64,
      newTab: false,
    });
  }, [docPath]);

  const onDrop = useCallback(
    (e: DragEvent<HTMLDivElement>) => {
      e.preventDefault();
      e.stopPropagation();
      setDragActive(false);
      const file = e.dataTransfer?.files?.[0];
      if (file) {
        void handleOpenBrowserFile(file);
      }
    },
    [handleOpenBrowserFile],
  );

  const onDragOver = useCallback((e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.stopPropagation();
    setDragActive(true);
  }, []);

  const onDragLeave = useCallback((e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setDragActive(false);
  }, []);

  const doc = docEntry?.doc;
  const activeSheet = doc?.sheets?.[activeSheetIdx] ?? doc?.sheets?.[0];

  const activeFormulaEntries = useMemo(() => {
    if (!activeSheet?.formulas) return [];
    return Object.entries(activeSheet.formulas)
      .map(([key, formula]) => {
        const [rStr, cStr] = key.split(',');
        const rIdx = Number(rStr);
        const cIdx = Number(cStr);
        const ref = `${excelColumnLabel(cIdx)}${rIdx + 1}`;
        const val = activeSheet.rows[rIdx]?.[cIdx] ?? '';
        return { key, rIdx, cIdx, ref, formula, val };
      })
      .sort((a, b) => (a.rIdx !== b.rIdx ? a.rIdx - b.rIdx : a.cIdx - b.cIdx));
  }, [activeSheet]);

  const sheetStats = useMemo(() => {
    if (!activeSheet) return null;
    const dataRows = firstRowAsHeader && activeSheet.rows.length > 1
      ? activeSheet.rows.slice(1)
      : activeSheet.rows;
    let targetCol = selectedCell?.c ?? -1;
    const readNums = (col: number) => {
      const nums: number[] = [];
      let nonEmpty = 0;
      for (const r of dataRows) {
        const raw = (r[col] ?? '').trim();
        if (!raw) continue;
        nonEmpty++;
        const parsed = Number(raw.replace(/[$,%\s]/g, ''));
        if (Number.isFinite(parsed)) nums.push(parsed);
      }
      return { nums, nonEmpty };
    };
    let stats = targetCol >= 0 ? readNums(targetCol) : { nums: [], nonEmpty: 0 };
    if (stats.nums.length === 0) {
      for (let c = 0; c < activeSheet.totalCols; c++) {
        const probe = readNums(c);
        if (probe.nums.length > 0) {
          targetCol = c;
          stats = probe;
          break;
        }
      }
    }
    if (targetCol < 0) targetCol = 0;
    const sum = stats.nums.reduce((a, b) => a + b, 0);
    const avg = stats.nums.length ? sum / stats.nums.length : 0;
    const min = stats.nums.length ? Math.min(...stats.nums) : 0;
    const max = stats.nums.length ? Math.max(...stats.nums) : 0;
    const fmt = (n: number) =>
      Math.abs(n % 1) < 1e-6 ? n.toLocaleString() : n.toLocaleString(undefined, { maximumFractionDigits: 4 });
    return {
      colLabel: excelColumnLabel(targetCol),
      nonEmpty: stats.nonEmpty,
      numericCount: stats.nums.length,
      sum: fmt(sum),
      avg: fmt(avg),
      min: fmt(min),
      max: fmt(max),
      formulaCount: activeFormulaEntries.length,
    };
  }, [activeSheet, firstRowAsHeader, selectedCell?.c, activeFormulaEntries.length]);

  const filteredFxCatalog = useMemo(() => {
    const q = fxSearch.trim().toLowerCase();
    return excelFunctions.filter((fn) => {
      if (fxCategory !== 'All' && fn.category !== fxCategory) return false;
      if (!q) return true;
      return (
        fn.name.toLowerCase().includes(q) ||
        fn.summary.toLowerCase().includes(q) ||
        fn.category.toLowerCase().includes(q)
      );
    });
  }, [excelFunctions, fxCategory, fxSearch]);

  const fxCategories = useMemo(() => {
    const seen = new Set<string>(['All']);
    for (const fn of excelFunctions) seen.add(fn.category);
    return Array.from(seen);
  }, [excelFunctions]);

  const sheetView = useMemo(() => {
    if (!activeSheet) return null;
    const rawRows = activeSheet.rows;
    const headerRow =
      firstRowAsHeader && rawRows.length > 0 ? rawRows[0] : null;
    const dataRows = firstRowAsHeader && rawRows.length > 0 ? rawRows.slice(1) : rawRows;
    const maxCols = Math.max(
      activeSheet.totalCols,
      headerRow?.length ?? 0,
      ...dataRows.slice(0, 80).map((r) => r.length),
      1,
    );
    const q = query.trim().toLowerCase();
    let indexed = dataRows.map((row, i) => ({
      row,
      rowNum: (firstRowAsHeader ? 2 : 1) + i,
      rawRowIdx: (firstRowAsHeader ? 1 : 0) + i,
    }));
    if (q) {
      indexed = indexed.filter(
        (item) =>
          item.row.some((c) => c.toLowerCase().includes(q)) ||
          item.row.some((_, cIdx) =>
            (activeSheet.formulas?.[`${item.rawRowIdx},${cIdx}`] ?? '').toLowerCase().includes(q),
          ),
      );
    }
    if (sortCol !== null) {
      const { idx, asc } = sortCol;
      indexed = [...indexed].sort((a, b) => {
        const av = a.row[idx] ?? '';
        const bv = b.row[idx] ?? '';
        const an = Number(av.replace(/,/g, ''));
        const bn = Number(bv.replace(/,/g, ''));
        const cmp =
          av !== '' && bv !== '' && Number.isFinite(an) && Number.isFinite(bn)
            ? an - bn
            : av.localeCompare(bv, undefined, { numeric: true, sensitivity: 'base' });
        return asc ? cmp : -cmp;
      });
    }
    return { headerRow, rows: indexed, maxCols };
  }, [activeSheet, firstRowAsHeader, query, sortCol]);

  const runFormulaEval = useCallback(
    (expr: string) => {
      if (!doc || !expr.trim()) return;
      evalExcelFormula({
        path: doc.path,
        sheetIndex: activeSheetIdx,
        row: selectedCell ? selectedCell.r - 1 : 0,
        col: selectedCell ? selectedCell.c : 0,
        formula: expr.trim(),
      });
    },
    [doc, activeSheetIdx, selectedCell, evalExcelFormula],
  );

  const exportSheetCsv = useCallback(() => {
    if (!doc || !activeSheet) return;
    const esc = (v: string) =>
      /[",\n\r]/.test(v) ? `"${v.replace(/"/g, '""')}"` : v;
    const lines = activeSheet.rows.map((r) => r.map(esc).join(',')).join('\r\n');
    const blob = new Blob([lines], { type: 'text/csv;charset=utf-8' });
    const blobUrl = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = blobUrl;
    a.download = `${doc.fileName.replace(/\.[^.]+$/, '')}-${activeSheet.name}.csv`;
    a.click();
    URL.revokeObjectURL(blobUrl);
  }, [doc, activeSheet]);

  const copyDocumentText = useCallback(async (target: ParsedDocument) => {
    try {
      await navigator.clipboard.writeText(target.rawText || '');
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard restricted
    }
  }, []);

  if (!docPath) {
    return (
      <div
        className={`doc-hub-page ${dragActive ? 'is-drag-active' : ''}`}
        onDragOver={onDragOver}
        onDragLeave={onDragLeave}
        onDrop={onDrop}
      >
        <input
          ref={fileInputRef}
          type="file"
          hidden
          accept=".pdf,.doc,.docx,.docm,.odt,.rtf,.xls,.xlsx,.xlsm,.xlsb,.ods,.csv,.tsv,.ppt,.pptx,.pptm,.odp,.epub,.md,.markdown,.txt,.json,.xml,.yaml,.yml,.log,.html,.htm,.svg"
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (f) void handleOpenBrowserFile(f);
            e.target.value = '';
          }}
        />
        <div className="doc-hub-card">
          <div className="doc-hub-icon">
            <BookOpen size={26} />
          </div>
          <h1>Brexzen Document Studio</h1>
          <p className="doc-hub-subtitle">
            Read PDFs, Microsoft Word documents, multi-sheet Excel workbooks, PowerPoint decks,
            EPUB books, Markdown, and code cleanly offline inside any tab or Split View pane.
          </p>
          <div className="doc-hub-actions">
            <UiButton
              size="md"
              variant="primary"
              onClick={() => postToHost({ type: 'open_document_dialog' })}
              icon={<FolderOpen size={15} strokeWidth={1.6} />}
            >
              Open file from computer…
            </UiButton>
            <UiButton
              size="md"
              onClick={() => fileInputRef.current?.click()}
              icon={<Upload size={15} strokeWidth={1.6} />}
            >
              Browse document…
            </UiButton>
          </div>
          <div className="doc-drop-hint">
            Or drag and drop any `.pdf`, `.docx`, `.doc`, `.xlsx`, `.xls`, `.csv`, `.pptx`, `.epub`, `.md`, or `.json` file anywhere here — or paste a file path into the Omnibox (`Ctrl+L`).
          </div>
          <div className="doc-format-grid">
            <div className="doc-format-tile">
              <BookOpen size={16} />
              <strong>PDF & eBooks</strong>
              <span>Visual PDF engine, Reader text view, AI summary & EPUB chapters</span>
            </div>
            <div className="doc-format-tile">
              <FileText size={16} />
              <strong>Word & Docs</strong>
              <span>DOCX, DOC, ODT, RTF, Markdown with tables & reading themes</span>
            </div>
            <div className="doc-format-tile">
              <FileSpreadsheet size={16} />
              <strong>Excel & Sheets</strong>
              <span>XLSX, XLS, XLSM, XLSB, ODS, CSV, TSV multi-sheet grid & sort</span>
            </div>
            <div className="doc-format-tile">
              <Presentation size={16} />
              <strong>Slides & Code</strong>
              <span>PPTX, PPT, ODP slide decks with speaker notes, JSON, XML & source code</span>
            </div>
          </div>
        </div>
      </div>
    );
  }

  if (!docEntry || docEntry.status === 'loading') {
    return (
      <div className="doc-hub-page">
        <div className="doc-hub-card" style={{ maxWidth: 460 }}>
          <div className="doc-hub-icon">
            <FileText size={24} />
          </div>
          <h2 style={{ margin: 0, fontSize: 17 }}>Opening Document…</h2>
          <p className="doc-hub-subtitle" style={{ marginBottom: 0, wordBreak: 'break-all' }}>
            {docPath}
          </p>
        </div>
      </div>
    );
  }

  if (docEntry.status === 'error' || !doc) {
    return (
      <div className="doc-hub-page">
        <div className="doc-hub-card" style={{ maxWidth: 520 }}>
          <div className="doc-hub-icon" style={{ color: '#f59e0b' }}>
            <AlertTriangle size={24} />
          </div>
          <h2 style={{ margin: 0, fontSize: 17 }}>Could Not Open Document</h2>
          <p className="doc-hub-subtitle" style={{ wordBreak: 'break-all' }}>
            {docEntry.error || docPath}
          </p>
          <div className="doc-hub-actions">
            <button
              className="btn btn-primary"
              onClick={() => requestDocumentLoad(docPath, tabId)}
            >
              Try Again
            </button>
            <button
              className="btn"
              onClick={() => postToHost({ type: 'open_document_dialog' })}
            >
              <FolderOpen size={14} /> Open Another File…
            </button>
          </div>
        </div>
      </div>
    );
  }

  const isReaderLike =
    doc.category === 'word' ||
    doc.category === 'ebook' ||
    doc.category === 'pdf' ||
    doc.category === 'markdown' ||
    doc.category === 'text';

  return (
    <div
      className={`doc-viewer-root theme-${theme} ${compact ? 'is-compact' : ''} ${dragActive ? 'is-drag-active' : ''}`}
      onDragOver={onDragOver}
      onDragLeave={onDragLeave}
      onDrop={onDrop}
    >
      <div className="doc-toolbar">
        <div className="doc-toolbar-title-wrap">
          <span className="doc-format-badge">
            {categoryIcon(doc.category)}
            <span>{doc.formatLabel}</span>
          </span>
          <div className="doc-title-stack">
            <div className="doc-title-text" title={doc.path}>
              {doc.title || doc.fileName}
            </div>
            <div className="doc-meta-row">
              <span>{doc.fileName}</span>
              <span>·</span>
              <span>{formatBytes(doc.sizeBytes)}</span>
              {doc.category === 'spreadsheet' && (
                <>
                  <span>·</span>
                  <span>
                    {doc.sheets.length} {doc.sheets.length === 1 ? 'sheet' : 'sheets'}
                  </span>
                </>
              )}
              {doc.category === 'presentation' && (
                <>
                  <span>·</span>
                  <span>{doc.slides.length} slides</span>
                </>
              )}
              {doc.wordCount > 0 && doc.category !== 'spreadsheet' && (
                <>
                  <span>·</span>
                  <span>{doc.wordCount.toLocaleString()} words</span>
                </>
              )}
              {doc.author && (
                <>
                  <span>·</span>
                  <span>{doc.author}</span>
                </>
              )}
            </div>
          </div>
        </div>

        <div className="doc-toolbar-controls">
          <label className="doc-search-box">
            <Search size={13} />
            <input
              type="search"
              placeholder={doc.category === 'spreadsheet' ? 'Filter rows…' : 'Search text…'}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </label>

          {doc.extension === 'pdf' && doc.fileUrl && (
            <button
              className="btn btn-sm btn-primary"
              title="Switch to full Chromium Visual PDF renderer"
              onClick={() =>
                postToHost({
                  type: 'navigate',
                  input: doc.fileUrl,
                  targetTabId: tabId,
                  newTab: false,
                })
              }
            >
              <ExternalLink size={13} /> Visual PDF
            </button>
          )}

          {doc.category === 'spreadsheet' && activeSheet && (
            <>
              <UiButton
                variant={firstRowAsHeader ? 'primary' : 'default'}
                onClick={() => setFirstRowAsHeader((v) => !v)}
                title="Treat Row 1 as Table Headers"
                icon={<Table2 size={13} strokeWidth={1.6} />}
              >
                Headers
              </UiButton>
              <UiButton
                variant={showFormulas ? 'primary' : 'default'}
                onClick={() => setShowFormulas((v) => !v)}
                title="Show underlying Excel formulas in grid cells"
              >
                Show fx
              </UiButton>
              <UiButton
                variant={fxDrawerOpen ? 'primary' : 'default'}
                onClick={() => setFxDrawerOpen((v) => !v)}
                title="Browse 80+ Excel formula functions and workbook formulas"
                icon={<Calculator size={13} strokeWidth={1.6} />}
              >
                Functions {excelFunctions.length ? `(${excelFunctions.length})` : ''}
              </UiButton>
              <UiButton
                onClick={exportSheetCsv}
                title="Download active sheet as CSV"
                icon={<Download size={13} strokeWidth={1.6} />}
              >
                CSV
              </UiButton>
            </>
          )}

          {isReaderLike && (
            <>
              <div className="doc-seg-group" title="Reading Theme">
                {(['auto', 'paper', 'sepia', 'night'] as ReadingTheme[]).map((tMode) => (
                  <button
                    key={tMode}
                    className={`doc-seg-btn ${theme === tMode ? 'is-active' : ''}`}
                    onClick={() => setTheme(tMode)}
                  >
                    {tMode === 'auto' ? 'Auto' : tMode[0].toUpperCase() + tMode.slice(1)}
                  </button>
                ))}
              </div>
              <div className="doc-seg-group" title="Text Size">
                <button
                  className="doc-seg-btn"
                  onClick={() => setFontScale((s) => Math.max(0.8, Number((s - 0.1).toFixed(2))))}
                >
                  A-
                </button>
                <button
                  className="doc-seg-btn"
                  onClick={() => setFontScale((s) => Math.min(1.5, Number((s + 0.1).toFixed(2))))}
                >
                  A+
                </button>
              </div>
            </>
          )}

          {doc.category === 'codeOrData' && (
            <button
              className={`btn btn-sm ${wrapCode ? 'btn-primary' : ''}`}
              onClick={() => setWrapCode((v) => !v)}
            >
              <WrapText size={13} /> Wrap
            </button>
          )}

          <button
            className="btn btn-sm"
            title="Summarize or ask AI about this document"
            onClick={() => postToHost({ type: 'trigger_command', commandId: 'view.summarize' })}
          >
            <Sparkles size={13} /> Ask AI
          </button>

          <button className="btn btn-sm" onClick={() => void copyDocumentText(doc)}>
            <Copy size={13} /> {copied ? 'Copied' : 'Copy'}
          </button>

          <button
            className="btn btn-sm"
            title="Open another file"
            onClick={() => postToHost({ type: 'open_document_dialog' })}
          >
            <FolderOpen size={13} /> Open
          </button>
        </div>
      </div>

      {doc.warning && (
        <div className="doc-warning-banner">
          <AlertTriangle size={14} />
          <span>{doc.warning}</span>
        </div>
      )}

      {doc.category === 'spreadsheet' && activeSheet && sheetView && (
        <div className="doc-sheet-layout">
          <div className="doc-sheet-main">
            {doc.sheets.length > 1 && (
              <div className="doc-sheet-tabs">
                {doc.sheets.map((s, idx) => (
                  <button
                    key={`${s.name}-${idx}`}
                    className={`doc-sheet-tab ${idx === activeSheetIdx ? 'is-active' : ''}`}
                    onClick={() => {
                      setActiveSheetIdx(idx);
                      setSelectedCell(null);
                      setFormulaDraft('');
                      setSortCol(null);
                    }}
                  >
                    <FileSpreadsheet size={12} strokeWidth={1.6} />
                    <span>{s.name}</span>
                    <span className="doc-sheet-count">{s.totalRows}</span>
                  </button>
                ))}
              </div>
            )}

            <form
              className="doc-fx-bar"
              onSubmit={(e) => {
                e.preventDefault();
                runFormulaEval(formulaDraft);
              }}
            >
              <span className="doc-fx-namebox">
                {selectedCell ? `${excelColumnLabel(selectedCell.c)}${selectedCell.r}` : 'A1'}
              </span>
              <span className="doc-fx-badge" aria-hidden="true">
                fx
              </span>
              <input
                className="doc-fx-input"
                placeholder="Type an Excel formula (e.g. =SUM(B2:B4), =PMT(0.06/12,12,-1200))"
                value={formulaDraft}
                onChange={(e) => setFormulaDraft(e.target.value)}
              />
              <UiButton
                type="submit"
                variant="primary"
                disabled={!formulaDraft.trim()}
                icon={<Play size={11} strokeWidth={1.6} />}
              >
                Eval
              </UiButton>
              {lastExcelEval &&
              lastExcelEval.path === doc.path &&
              (lastExcelEval.sheetIndex ?? activeSheetIdx) === activeSheetIdx ? (
                <span className={`doc-fx-result ${lastExcelEval.ok ? '' : 'is-err'}`}>
                  {lastExcelEval.ok ? `= ${lastExcelEval.value ?? ''}` : lastExcelEval.error || '#ERROR!'}
                </span>
              ) : selectedCell?.formula ? (
                <span className="doc-fx-result">= {selectedCell.val || '(empty)'}</span>
              ) : null}
            </form>

            <div className="doc-sheet-scroll">
              <table className="doc-sheet-table">
                <thead>
                  <tr>
                    <th className="doc-row-gutter">#</th>
                    {Array.from({ length: sheetView.maxCols }, (_, cIdx) => {
                      const colLabel = excelColumnLabel(cIdx);
                      const hdrText = sheetView.headerRow?.[cIdx];
                      const sorted = sortCol?.idx === cIdx;
                      return (
                        <th
                          key={cIdx}
                          className={`doc-col-head ${sorted ? 'is-sorted' : ''}`}
                          onClick={() =>
                            setSortCol((prev) =>
                              prev?.idx === cIdx
                                ? prev.asc
                                  ? { idx: cIdx, asc: false }
                                  : null
                                : { idx: cIdx, asc: true },
                            )
                          }
                          title={`Sort column ${colLabel}`}
                        >
                          <div className="doc-col-letter">{colLabel}</div>
                          {hdrText ? <div className="doc-col-title">{hdrText}</div> : null}
                        </th>
                      );
                    })}
                  </tr>
                </thead>
                <tbody>
                  {sheetView.rows.map(({ row, rowNum, rawRowIdx }) => (
                    <tr key={rowNum}>
                      <td className="doc-row-gutter">{rowNum}</td>
                      {Array.from({ length: sheetView.maxCols }, (_, cIdx) => {
                        const val = row[cIdx] ?? '';
                        const cellFormula = activeSheet.formulas?.[`${rawRowIdx},${cIdx}`];
                        const isSel = selectedCell?.r === rowNum && selectedCell?.c === cIdx;
                        const isNumeric = !showFormulas && val !== '' && /^[+-]?[$€£¥]?[\d,]+(\.\d+)?%?$/.test(val.trim());
                        const displayVal = showFormulas && cellFormula ? cellFormula : val;
                        return (
                          <td
                            key={cIdx}
                            className={[
                              isSel ? 'is-selected' : '',
                              cellFormula ? 'doc-cell-formula' : '',
                              isNumeric ? 'doc-cell-numeric' : '',
                            ]
                              .filter(Boolean)
                              .join(' ')}
                            title={cellFormula ? `${cellFormula} → ${val}` : val}
                            onClick={() => {
                              setSelectedCell({ r: rowNum, c: cIdx, val, formula: cellFormula });
                              setFormulaDraft(cellFormula || val);
                            }}
                          >
                            {highlightQuery(displayVal, query)}
                          </td>
                        );
                      })}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            {sheetStats && (
              <div className="doc-stats-footer">
                <div className="doc-stats-pills">
                  <span>
                    Column <strong>{sheetStats.colLabel}</strong>
                  </span>
                  <span>
                    Count <strong>{sheetStats.nonEmpty}</strong>
                  </span>
                  {sheetStats.numericCount > 0 && (
                    <>
                      <span>
                        Sum <strong>{sheetStats.sum}</strong>
                      </span>
                      <span>
                        Average <strong>{sheetStats.avg}</strong>
                      </span>
                      <span>
                        Min <strong>{sheetStats.min}</strong>
                      </span>
                      <span>
                        Max <strong>{sheetStats.max}</strong>
                      </span>
                    </>
                  )}
                </div>
                <div className="doc-stats-pills">
                  <span>
                    Formulas <strong>{sheetStats.formulaCount}</strong>
                  </span>
                  <span>
                    Rows <strong>{sheetView.rows.length}</strong> / {activeSheet.totalRows}
                  </span>
                </div>
              </div>
            )}
          </div>

          {fxDrawerOpen && (
            <aside className="doc-fx-drawer">
              <div className="doc-fx-drawer-head">
                <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                    <Calculator size={14} strokeWidth={1.6} />
                    <span style={{ fontWeight: 600, fontSize: 13 }}>Excel Functions</span>
                    <UiBadge>{filteredFxCatalog.length}</UiBadge>
                  </div>
                  <button
                    type="button"
                    className="icon-btn"
                    title="Close panel"
                    onClick={() => setFxDrawerOpen(false)}
                  >
                    <X size={13} strokeWidth={1.6} />
                  </button>
                </div>
                <UiSearchInput
                  value={fxSearch}
                  onChange={setFxSearch}
                  placeholder="Search SUM, VLOOKUP, PMT…"
                  onClear={() => setFxSearch('')}
                />
                <div className="doc-fx-cat-row">
                  {fxCategories.map((cat) => (
                    <button
                      key={cat}
                      type="button"
                      className={`doc-fx-cat-btn ${fxCategory === cat ? 'is-active' : ''}`}
                      onClick={() => setFxCategory(cat)}
                    >
                      {cat}
                    </button>
                  ))}
                </div>
              </div>

              <div className="doc-fx-list">
                {activeFormulaEntries.length > 0 && !fxSearch.trim() && fxCategory === 'All' && (
                  <div className="doc-fx-card">
                    <div className="doc-fx-card-head">
                      <span style={{ fontSize: 12, fontWeight: 600 }}>Sheet formulas</span>
                      <UiBadge tone="accent">{activeFormulaEntries.length}</UiBadge>
                    </div>
                    {activeFormulaEntries.slice(0, 12).map((entry) => (
                      <button
                        key={entry.key}
                        type="button"
                        className="btn ui-btn-ghost"
                        style={{ justifyContent: 'space-between', width: '100%', padding: '3px 6px', height: 24 }}
                        onClick={() => {
                          setSelectedCell({
                            r: entry.rIdx + 1,
                            c: entry.cIdx,
                            val: entry.val,
                            formula: entry.formula,
                          });
                          setFormulaDraft(entry.formula);
                          runFormulaEval(entry.formula);
                        }}
                      >
                        <span style={{ fontFamily: 'var(--font-mono)', fontSize: 11 }}>{entry.ref}</span>
                        <span
                          style={{
                            fontFamily: 'var(--font-mono)',
                            fontSize: 11,
                            color: 'var(--accent)',
                            overflow: 'hidden',
                            textOverflow: 'ellipsis',
                          }}
                        >
                          {entry.formula}
                        </span>
                      </button>
                    ))}
                  </div>
                )}

                {filteredFxCatalog.map((fn) => (
                  <div key={fn.name} className="doc-fx-card">
                    <div className="doc-fx-card-head">
                      <span style={{ fontWeight: 600, fontSize: 12.5 }}>{fn.name}</span>
                      <UiButton
                        size="sm"
                        onClick={() => {
                          setFormulaDraft(fn.example);
                          runFormulaEval(fn.example);
                        }}
                      >
                        Try
                      </UiButton>
                    </div>
                    <div className="doc-fx-syntax">{fn.syntax}</div>
                    <div className="doc-fx-summary">{fn.summary}</div>
                  </div>
                ))}
              </div>
            </aside>
          )}
        </div>
      )}

      {doc.category === 'presentation' && (
        <div className="doc-body-scroll">
          <div className="doc-slides-stack">
            {doc.slides
              .filter((sl) => {
                const q = query.trim().toLowerCase();
                if (!q) return true;
                return (
                  sl.title.toLowerCase().includes(q) ||
                  sl.body.some((b) => b.toLowerCase().includes(q)) ||
                  (sl.notes ?? '').toLowerCase().includes(q)
                );
              })
              .map((slide) => (
                <article key={slide.number} className="doc-slide-card">
                  <div className="doc-slide-num">Slide {slide.number}</div>
                  <h3>{highlightQuery(slide.title || `Slide ${slide.number}`, query)}</h3>
                  <ul>
                    {slide.body.map((line, i) => (
                      <li key={i}>{highlightQuery(line, query)}</li>
                    ))}
                  </ul>
                  {slide.notes && (
                    <div className="doc-slide-notes">
                      <strong>Speaker Notes:</strong> {highlightQuery(slide.notes, query)}
                    </div>
                  )}
                </article>
              ))}
          </div>
        </div>
      )}

      {doc.category === 'markdown' && doc.markdownHtml && (
        <div className="doc-body-scroll">
          <article
            className="doc-prose"
            style={{ fontSize: `${15.5 * fontScale}px` }}
            dangerouslySetInnerHTML={{
              __html: query.trim() ? highlightMarkdownHtml(doc.markdownHtml, query) : doc.markdownHtml,
            }}
          />
        </div>
      )}

      {(doc.category === 'codeOrData' ||
        (doc.category !== 'spreadsheet' &&
          doc.category !== 'presentation' &&
          !(doc.category === 'markdown' && doc.markdownHtml) &&
          doc.blocks.length === 0)) && (
        <div className="doc-body-scroll">
          <pre className={`doc-code-view ${wrapCode ? 'is-wrapped' : ''}`}>
            {doc.rawText.split(/\r?\n/).map((line, idx) => {
              const q = query.trim().toLowerCase();
              if (q && !line.toLowerCase().includes(q)) {
                return null;
              }
              return (
                <div key={idx} className="doc-code-line">
                  <span className="doc-line-no">{idx + 1}</span>
                  <span className="doc-line-text">{highlightQuery(line || ' ', query)}</span>
                </div>
              );
            })}
          </pre>
        </div>
      )}

      {doc.category !== 'spreadsheet' &&
        doc.category !== 'presentation' &&
        doc.category !== 'codeOrData' &&
        !(doc.category === 'markdown' && doc.markdownHtml) &&
        doc.blocks.length > 0 && (
          <div className="doc-body-scroll">
            <article className="doc-prose" style={{ fontSize: `${15.5 * fontScale}px` }}>
              {doc.blocks.map((b, i) => renderBlock(b, i, query))}
            </article>
          </div>
        )}
    </div>
  );
}

function renderBlock(block: DocumentBlock, key: number, query: string) {
  switch (block.kind) {
    case 'h1':
      return <h1 key={key}>{highlightQuery(block.text || '', query)}</h1>;
    case 'h2':
      return <h2 key={key}>{highlightQuery(block.text || '', query)}</h2>;
    case 'h3':
      return <h3 key={key}>{highlightQuery(block.text || '', query)}</h3>;
    case 'hr':
      return <hr key={key} />;
    case 'list':
      return (
        <ul key={key}>
          {(block.items || []).map((item, idx) => (
            <li key={idx}>{highlightQuery(item, query)}</li>
          ))}
        </ul>
      );
    case 'table':
      return (
        <div key={key} className="doc-inline-table-wrap">
          <table className="doc-inline-table">
            <tbody>
              {(block.rows || []).map((row, rIdx) => (
                <tr key={rIdx}>
                  {row.map((cell, cIdx) =>
                    rIdx === 0 ? (
                      <th key={cIdx}>{highlightQuery(cell, query)}</th>
                    ) : (
                      <td key={cIdx}>{highlightQuery(cell, query)}</td>
                    ),
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
    default:
      return <p key={key}>{highlightQuery(block.text || '', query)}</p>;
  }
}
