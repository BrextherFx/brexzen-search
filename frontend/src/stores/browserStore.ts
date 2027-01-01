import { create } from 'zustand';
import { postToHost } from '../services/ipc';
import type { BrowserStateSnapshot, ModalKind, OmniboxResult } from '../types/browser';
import type {
  DocumentEntryState,
  ExcelEvalResult,
  ExcelFunctionDef,
  ParsedDocument,
} from '../types/documents';

export interface OmniboxContext {
  newTab?: boolean;
  targetTabId?: string | null;
  prefill?: string;
}

export interface TabContextMenuState {
  tabId: string;
  x: number;
  y: number;
}

interface BrowserStore {
  snapshot: BrowserStateSnapshot | null;
  modal: ModalKind;
  omniboxContext: OmniboxContext;
  omniboxReqId: number;
  omniboxResults: OmniboxResult[];
  omniboxIndex: number;
  findCount: number;
  findIndex: number;
  dragTabId: string | null;
  contextMenu: TabContextMenuState | null;
  settingsSection: string;
  documentsByPath: Record<string, DocumentEntryState>;
  excelFunctions: ExcelFunctionDef[];
  lastExcelEval: ExcelEvalResult | null;

  applyHostMessage: (msg: Record<string, unknown>) => void;
  openModal: (modal: ModalKind, ctx?: OmniboxContext) => void;
  closeAllModals: () => void;
  queryOmnibox: (query: string) => void;
  setOmniboxIndex: (idx: number) => void;
  setContextMenu: (cm: TabContextMenuState | null) => void;
  setDragTabId: (id: string | null) => void;
  setSettingsSection: (sec: string) => void;
  requestDocumentLoad: (path: string, tabId?: string | null) => void;
  evalExcelFormula: (opts: {
    path: string;
    sheetIndex: number;
    row?: number;
    col?: number;
    formula: string;
    reqId?: string;
  }) => void;
}

export const useBrowserStore = create<BrowserStore>((set, get) => ({
  snapshot: null,
  modal: null,
  omniboxContext: {},
  omniboxReqId: 1,
  omniboxResults: [],
  omniboxIndex: 0,
  findCount: 0,
  findIndex: 0,
  dragTabId: null,
  contextMenu: null,
  settingsSection: 'general',
  documentsByPath: {},
  excelFunctions: [],
  lastExcelEval: null,

  applyHostMessage: (msg) => {
    const t = typeof msg.type === 'string' ? msg.type : '';
    if (t === 'document_loaded' && typeof msg.path === 'string' && msg.document) {
      const pathKey = msg.path;
      const doc = msg.document as ParsedDocument;
      const prev = { ...get().documentsByPath };
      prev[pathKey] = { status: 'ready', doc, updatedAt: Date.now() };
      const keys = Object.keys(prev);
      if (keys.length > 8) {
        keys
          .sort((a, b) => prev[a].updatedAt - prev[b].updatedAt)
          .slice(0, keys.length - 8)
          .forEach((k) => delete prev[k]);
      }
      const catalog = Array.isArray(msg.excelFunctions)
        ? (msg.excelFunctions as ExcelFunctionDef[])
        : get().excelFunctions;
      set({ documentsByPath: prev, excelFunctions: catalog });
      return;
    }
    if (t === 'excel_eval_result' && typeof msg.formula === 'string') {
      set({
        lastExcelEval: {
          path: String(msg.path || ''),
          sheetIndex: Number(msg.sheetIndex || 0),
          row: Number(msg.row || 0),
          col: Number(msg.col || 0),
          formula: String(msg.formula || ''),
          reqId: typeof msg.reqId === 'string' ? msg.reqId : null,
          ok: Boolean(msg.ok),
          value: typeof msg.value === 'string' ? msg.value : null,
          error: typeof msg.error === 'string' ? msg.error : null,
        },
      });
      return;
    }
    if (t === 'document_error' && typeof msg.path === 'string') {
      const pathKey = msg.path;
      set({
        documentsByPath: {
          ...get().documentsByPath,
          [pathKey]: {
            status: 'error',
            error: typeof msg.error === 'string' ? msg.error : 'Unable to open document.',
            updatedAt: Date.now(),
          },
        },
      });
      return;
    }
    if (t === 'hover_link') {
      const snap = get().snapshot;
      if (snap) {
        set({ snapshot: { ...snap, hoveredLink: (msg.href as string) || '' } });
      }
      return;
    }
    if (t === 'omnibox_results') {
      if ((msg.requestId as number) === get().omniboxReqId) {
        set({
          omniboxResults: (msg.results as OmniboxResult[]) || [],
          omniboxIndex: 0,
        });
      }
      return;
    }
    if (t === 'find_results') {
      set({
        findCount: (msg.count as number) || 0,
        findIndex: (msg.activeIndex as number) || 0,
      });
      return;
    }
    if (t === 'ui_action') {
      const action = typeof msg.action === 'string' ? msg.action : '';
      if (action === 'open_omnibox') {
        get().openModal('omnibox', {
          newTab: Boolean(msg.newTab),
          targetTabId: null,
          prefill: '',
        });
      } else if (action === 'open_split_search') {
        const tabId = typeof msg.tabId === 'string' ? msg.tabId : '';
        get().closeAllModals();
        requestAnimationFrame(() => {
          const input = (
            tabId
              ? document.querySelector<HTMLInputElement>(
                  `.split-pane-col[data-split-tab-id="${tabId}"] .home-search-input`,
                )
              : null
          ) ?? document.querySelector<HTMLInputElement>('.split-pane-col.is-focused .home-search-input');
          input?.focus();
        });
      } else if (action === 'open_switcher') {
        get().openModal('switcher');
      } else if (action === 'open_capture') {
        get().openModal('capture');
      } else if (action === 'open_media') {
        get().openModal('media');
      } else if (action === 'close_modals') {
        get().closeAllModals();
      }
      return;
    }

    // Full state snapshot
    const nextSnap = msg as unknown as BrowserStateSnapshot;
    const prevModal = get().modal;
    let nextModal = prevModal;
    if (nextSnap.consentQueue?.length) {
      nextModal = 'consent';
    } else if (nextSnap.modalOpen === 'quit') {
      nextModal = 'quit';
    } else if (nextSnap.peekUrl) {
      nextModal = 'peek';
    } else if (prevModal === 'peek') {
      nextModal = null;
    } else if (!nextSnap.settings?.welcomed && prevModal === null && !window.location.search.includes('launcher=1')) {
      nextModal = 'welcome';
    }
    set({ snapshot: nextSnap, modal: nextModal });
  },

  openModal: (modal, ctx = {}) => {
    const reqId = get().omniboxReqId + 1;
    set({
      modal,
      omniboxContext: modal === 'omnibox' ? ctx : get().omniboxContext,
      omniboxReqId: modal === 'omnibox' ? reqId : get().omniboxReqId,
      omniboxResults: modal === 'omnibox' ? [] : get().omniboxResults,
      omniboxIndex: 0,
      contextMenu: null,
    });
    if (modal === 'omnibox') {
      postToHost({
        type: 'omnibox_query',
        query: ctx.prefill || '',
        requestId: reqId,
      });
    }
  },

  closeAllModals: () => {
    const cur = get().modal;
    if (cur === 'peek') postToHost({ type: 'close_peek' });
    if (cur === 'welcome') postToHost({ type: 'update_settings', patch: { welcomed: true } });
    set({ modal: null, contextMenu: null });
  },

  queryOmnibox: (query) => {
    const reqId = get().omniboxReqId + 1;
    set({
      omniboxReqId: reqId,
      omniboxIndex: 0,
      ...(query.trim().length === 0 ? { omniboxResults: [] } : {}),
    });
    postToHost({ type: 'omnibox_query', query, requestId: reqId });
  },

  setOmniboxIndex: (omniboxIndex) => set({ omniboxIndex }),
  setContextMenu: (contextMenu) => set({ contextMenu }),
  setDragTabId: (dragTabId) => set({ dragTabId }),
  setSettingsSection: (settingsSection) => set({ settingsSection }),
  requestDocumentLoad: (path, tabId) => {
    const key = path.trim();
    if (!key) return;
    set({
      documentsByPath: {
        ...get().documentsByPath,
        [key]: { status: 'loading', updatedAt: Date.now() },
      },
    });
    postToHost({ type: 'load_document', path: key, tabId: tabId || null });
  },
  evalExcelFormula: ({ path, sheetIndex, row = 0, col = 0, formula, reqId }) => {
    postToHost({
      type: 'eval_excel_formula',
      path,
      sheetIndex,
      row,
      col,
      formula,
      reqId: reqId || `fx-${Date.now()}`,
    });
  },
}));
